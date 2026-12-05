package com.example.kafka.rpc.client;

import java.nio.charset.StandardCharsets;
import java.util.UUID;
import java.util.concurrent.TimeUnit;

import org.springframework.kafka.core.KafkaTemplate;
import org.springframework.stereotype.Component;

import org.apache.kafka.clients.producer.ProducerRecord;

import com.example.kafka.rpc.contract.QuoteRequest;
import com.example.kafka.rpc.contract.QuoteResponse;
import com.example.kafka.rpc.contract.RpcTopics;

/**
 * shared 模式：手工复刻 ReplyingKafkaTemplate 的机制——
 * 手拼 {@code kafka_replyTopic}/{@code kafka_correlationId} 头发送请求，
 * 回复由 {@link SharedReplyListener} 完成 {@link SharedReplyRegistry} 里的 future。
 * <p>
 * 与 replying 模式的差别：这就是"模板替你做了什么"的展开版，行为一致、成本可见。
 */
@Component
public class SharedReplyRpcClient {

    private final KafkaTemplate<String, QuoteRequest> template;
    private final SharedReplyRegistry registry;

    public SharedReplyRpcClient(
            @org.springframework.beans.factory.annotation.Qualifier("rpcRequestTemplate")
            KafkaTemplate<String, QuoteRequest> template, SharedReplyRegistry registry) {
        this.template = template;
        this.registry = registry;
    }

    public QuoteResponse call(QuoteRequest request, java.time.Duration timeout) {
        String correlationId = UUID.randomUUID().toString();
        // 纪律一：先登记、后发送
        this.registry.register(correlationId);
        try {
            ProducerRecord<String, QuoteRequest> record =
                    new ProducerRecord<>(RpcTopics.REQUEST_TOPIC, request.sku(), request);
            record.headers().add(RpcTopics.HDR_REPLY_TOPIC,
                    RpcTopics.REPLY_TOPIC.getBytes(StandardCharsets.UTF_8));
            record.headers().add(RpcTopics.HDR_CORRELATION_ID,
                    correlationId.getBytes(StandardCharsets.UTF_8));
            // 发送确认（acks=all 的 broker 回执）不等于对方处理完；真正的等待在 await
            this.template.send(record).get(timeout.toMillis(), TimeUnit.MILLISECONDS);
        }
        catch (Exception ex) {
            this.registry.remove(correlationId);
            throw new RpcFailedException("请求发送失败", ex);
        }
        // 纪律二：await 内部对成功、超时、失败都会清理登记项
        return this.registry.await(correlationId, timeout);
    }
}
