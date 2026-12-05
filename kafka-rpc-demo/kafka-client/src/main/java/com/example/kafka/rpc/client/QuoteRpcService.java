package com.example.kafka.rpc.client;

import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

import org.springframework.kafka.KafkaException;
import org.springframework.kafka.requestreply.KafkaReplyTimeoutException;
import org.springframework.kafka.requestreply.ReplyingKafkaTemplate;
import org.springframework.kafka.requestreply.RequestReplyFuture;
import org.springframework.stereotype.Service;

import org.apache.kafka.clients.producer.ProducerRecord;

import com.example.kafka.rpc.contract.QuoteRequest;
import com.example.kafka.rpc.contract.QuoteResponse;
import com.example.kafka.rpc.contract.RpcTopics;

/**
 * 同步调用的门面：同一个请求，三种传输形态。切换按请求进行（?mode=），无需重启。
 * <p>
 * 错误语义与 RabbitMQ 版对齐：<b>异常直抛</b>，由 {@link RpcExceptionAdvice} 映射为
 * HTTP 504（超时）/ 502（传输失败）/ 400（参数错误）。
 */
@Service
public class QuoteRpcService {

    private final ReplyingKafkaTemplate<String, QuoteRequest, QuoteResponse> replyingTemplate;
    private final SharedReplyRpcClient sharedClient;
    private final RawKafkaRpcClient rawClient;
    private final LatencyRecorder recorder;
    private final RpcClientProperties properties;

    public QuoteRpcService(ReplyingKafkaTemplate<String, QuoteRequest, QuoteResponse> replyingTemplate,
            SharedReplyRpcClient sharedClient, RawKafkaRpcClient rawClient,
            LatencyRecorder recorder, RpcClientProperties properties) {
        this.replyingTemplate = replyingTemplate;
        this.sharedClient = sharedClient;
        this.rawClient = rawClient;
        this.recorder = recorder;
        this.properties = properties;
    }

    public CallResult call(QuoteRequest request, Mode mode) {
        long start = System.nanoTime();
        try {
            QuoteResponse reply = switch (mode) {
                case REPLYING -> replyingCall(request, this.properties.getReplyTimeout());
                case SHARED -> this.sharedClient.call(request, this.properties.getReplyTimeout());
                case RAW -> this.rawClient.call(request, this.properties.getReplyTimeout());
            };
            double latencyMs = (System.nanoTime() - start) / 1_000_000.0;
            this.recorder.record(mode.name().toLowerCase(), latencyMs, "ok");
            return new CallResult(mode, reply, latencyMs);
        }
        catch (RuntimeException ex) {
            double latencyMs = (System.nanoTime() - start) / 1_000_000.0;
            this.recorder.record(mode.name().toLowerCase(), latencyMs,
                    ex instanceof RpcTimeoutException ? "timeout" : "failed");
            throw ex;
        }
    }

    /**
     * replying 模式：模板自动生成 correlationId，拿到 {@link RequestReplyFuture} 后阻塞等回复。
     * 回复值由模板的容器按本地类型反序列化（见 ClientKafkaConfig 的 replyConsumerFactory）。
     * <p>
     * 与 RabbitTemplate 的差异：超时是异常完成（{@code KafkaReplyTimeoutException}），不是返回 null。
     * 另有一个小竞态：调用线程 {@code future.get(timeout)} 的 JDK 超时可能比模板内部调度器的
     * {@code completeExceptionally} 早到几毫秒，所以两个超时都要接住。
     */
    private QuoteResponse replyingCall(QuoteRequest request, Duration timeout) {
        ProducerRecord<String, QuoteRequest> record =
                new ProducerRecord<>(RpcTopics.REQUEST_TOPIC, request.sku(), request);
        record.headers().add(RpcTopics.HDR_REPLY_TOPIC, RpcTopics.REPLY_TOPIC.getBytes(StandardCharsets.UTF_8));
        try {
            RequestReplyFuture<String, QuoteRequest, QuoteResponse> future =
                    this.replyingTemplate.sendAndReceive(record, timeout);
            // RequestReplyFuture extends CompletableFuture<ConsumerRecord<K,R>>（4.1.1 里 getReplyPayload 已移除）
            return future.get(timeout.toMillis(), TimeUnit.MILLISECONDS).value();
        }
        catch (ExecutionException ex) {
            if (ex.getCause() instanceof KafkaReplyTimeoutException) {
                throw new RpcTimeoutException("等回复超时（" + timeout.toMillis() + " ms）");
            }
            throw new RpcFailedException("等待回复失败", ex.getCause());
        }
        catch (TimeoutException ex) {
            // 与模板调度器的超时竞态：JDK 的 get 超时先触发
            throw new RpcTimeoutException("等回复超时（" + timeout.toMillis() + " ms）");
        }
        catch (InterruptedException ex) {
            Thread.currentThread().interrupt();
            throw new RpcFailedException("等待回复时被中断", ex);
        }
        catch (KafkaException ex) {
            throw new RpcFailedException("请求发送失败", ex);
        }
    }
}
