package com.example.rabbitmq.rpc.client;

import java.io.IOException;
import java.time.Duration;
import java.util.concurrent.TimeoutException;

import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.QuoteResponse;
import com.example.rabbitmq.rpc.contract.RpcNames;
import com.rabbitmq.client.AMQP;
import com.rabbitmq.client.Channel;
import com.rabbitmq.client.DefaultConsumer;
import com.rabbitmq.client.Envelope;

import org.springframework.amqp.core.Message;
import org.springframework.amqp.core.MessageProperties;
import org.springframework.amqp.rabbit.connection.Connection;
import org.springframework.amqp.rabbit.connection.ConnectionFactory;
import org.springframework.amqp.support.converter.MessageConverter;
import org.springframework.amqp.support.converter.SmartMessageConverter;
import org.springframework.core.ParameterizedTypeReference;
import org.springframework.stereotype.Component;

import jakarta.annotation.PreDestroy;

/**
 * 附录 E 骨架的“完整版”实例：一个专用 channel 常驻订阅 {@code amq.rabbitmq.reply-to}，
 * 回复由 AMQP 的 I/O 线程按 {@code correlationId} 调 {@link ReplyBridge#complete}，
 * 调用线程阻塞在 {@link ReplyBridge#call} 里。
 *
 * <p>与 {@link RawAmqpRpcClient}（骨架的退化版，每次调用独占 channel，一个 BlockingQueue 就够）相比，
 * 这里是真实的“登记表”形态：多个调用可以并发在途，靠 {@code correlationId} 对号入座。
 *
 * <p>与 {@code RabbitTemplate} 的差别（对照 {@code RabbitMQ同步调用实战.md} 附录 E）：
 * 超时在这里抛 {@link RpcTimeoutException}，Spring 吞掉后返回 {@code null}；
 * 迟到的回复在 {@link ReplyBridge#complete} 里返回 {@code false}，Spring 告警后拒绝且不重投。
 *
 * <p>注意 {@code basicConsume} 必须是 {@code autoAck=true}（broker 对伪队列的强制要求，见实战文档 5.1），
 * 且所有调用的 publish 共用这一个 channel，所以发送加了锁。
 */
@Component
public class ReplyBridgeRpcClient implements RpcTransport, AutoCloseable {

    private static final ParameterizedTypeReference<QuoteResponse> QUOTE_TYPE =
            new ParameterizedTypeReference<>() {
            };

    private final ConnectionFactory connectionFactory;
    private final MessageConverter converter;
    private final RpcClientProperties properties;
    private final ReplyBridge<Message> bridge = new ReplyBridge<>();
    private final Object publishLock = new Object();

    private Connection connection;   // 以下两个字段由 synchronized 方法保护
    private Channel channel;

    public ReplyBridgeRpcClient(ConnectionFactory connectionFactory, MessageConverter converter,
            RpcClientProperties properties) {

        this.connectionFactory = connectionFactory;
        this.converter = converter;
        this.properties = properties;
    }

    @Override
    public QuoteResponse call(QuoteRequest request) {
        long timeoutMs = this.properties.replyTimeout().toMillis();
        Message reply;
        try {
            // 调用线程：登记（call 内部）→ 发出（publish）→ 阻塞（future.get）
            reply = this.bridge.call(id -> publish(id, request), Duration.ofMillis(timeoutMs));
        }
        catch (TimeoutException ex) {
            // 骨架抛 TimeoutException；Spring 对应的是「返回 null」。迟到的回复照样没人接收
            throw new RpcTimeoutException(Mode.BRIDGE.id(), timeoutMs);
        }
        catch (InterruptedException ex) {
            Thread.currentThread().interrupt();
            throw new RpcFailedException(Mode.BRIDGE.id(), ex);
        }
        catch (Exception ex) {
            throw new RpcFailedException(Mode.BRIDGE.id(), ex);
        }
        try {
            // 类型提示必须用 ParameterizedTypeReference（实战文档 5.6 的坑）
            return (QuoteResponse) ((SmartMessageConverter) this.converter).fromMessage(reply, QUOTE_TYPE);
        }
        catch (RuntimeException ex) {
            throw new RpcFailedException(Mode.BRIDGE.id(), ex);
        }
    }

    /** 发送动作：由 {@link ReplyBridge#call} 在阻塞之前调用，id 必须随请求带走。 */
    private void publish(String correlationId, QuoteRequest request) {
        try {
            Channel channel = consumerChannel();
            byte[] payload = this.converter.toMessage(request, new MessageProperties()).getBody();
            AMQP.BasicProperties basicProperties = new AMQP.BasicProperties.Builder()
                    .replyTo(RpcNames.DIRECT_REPLY_TO)
                    .correlationId(correlationId)
                    .contentType(MessageProperties.CONTENT_TYPE_JSON)
                    .deliveryMode(1)          // 1=transient：RPC 请求不需要落盘
                    .build();
            // AMQP channel 不是线程安全的；并发的多个调用共用这一个 channel，发送要串行
            synchronized (this.publishLock) {
                channel.basicPublish("", RpcNames.REQUEST_QUEUE, basicProperties, payload);
            }
        }
        catch (Exception ex) {
            throw new IllegalStateException("bridge 模式发送请求失败", ex);
        }
    }

    /**
     * 懒创建常驻订阅：首次调用时建 channel 并 basicConsume，之后所有调用复用，
     * 不再像 temp/raw 模式那样每次 consume/cancel。
     */
    private synchronized Channel consumerChannel() throws IOException {
        if (this.channel != null && this.channel.isOpen()) {
            return this.channel;
        }
        closeQuietly();
        this.connection = this.connectionFactory.createConnection();
        this.channel = this.connection.createChannel(false);
        this.channel.basicConsume(RpcNames.DIRECT_REPLY_TO, true, new DefaultConsumer(this.channel) {
            @Override
            public void handleDelivery(String consumerTag, Envelope envelope,
                    AMQP.BasicProperties basicProperties, byte[] body) {

                String id = basicProperties.getCorrelationId();
                if (id == null) {
                    return;   // 没有关联 id 就没有人可唤醒
                }
                MessageProperties messageProperties = new MessageProperties();
                messageProperties.setContentType(MessageProperties.CONTENT_TYPE_JSON);
                // 回复线程：按 id 查表并完成，唤醒阻塞的调用线程（对应 RabbitTemplate.onMessage 2683）
                ReplyBridgeRpcClient.this.bridge.complete(id, new Message(body, messageProperties));
            }
        });
        return this.channel;
    }

    /** 当前在途的等待数，仅供测试断言「没有残留」。 */
    int pendingCount() {
        return this.bridge.pendingCount();
    }

    @Override
    @PreDestroy
    public void close() {
        closeQuietly();
    }

    private synchronized void closeQuietly() {
        try {
            if (this.channel != null) {
                this.channel.close();
            }
        }
        catch (Exception ignored) {
            // 关闭失败不影响退出
        }
        try {
            if (this.connection != null) {
                this.connection.close();
            }
        }
        catch (Exception ignored) {
        }
        this.channel = null;
        this.connection = null;
    }
}
