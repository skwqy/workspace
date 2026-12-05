package com.example.rabbitmq.rpc.client;

import com.rabbitmq.client.AMQP;
import com.rabbitmq.client.Channel;
import com.rabbitmq.client.DefaultConsumer;
import com.rabbitmq.client.Envelope;
import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.QuoteResponse;
import com.example.rabbitmq.rpc.contract.RpcNames;

import org.springframework.amqp.core.Message;
import org.springframework.amqp.core.MessageProperties;
import org.springframework.amqp.rabbit.connection.Connection;
import org.springframework.amqp.rabbit.connection.ConnectionFactory;
import org.springframework.amqp.support.converter.MessageConverter;
import org.springframework.amqp.support.converter.SmartMessageConverter;
import org.springframework.core.ParameterizedTypeReference;
import org.springframework.stereotype.Component;

import java.util.UUID;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

/**
 * 不用 Spring 的 sendAndReceive，裸写 AMQP 0-9-1 的同步调用。
 *
 * <p>这是 Direct Reply-To 的最小完整实现，三个动作缺一不可：
 * <ol>
 *   <li><b>同一个 channel</b> 上 {@code basic.consume("amq.rabbitmq.reply-to", autoAck=true)}</li>
 *   <li>同一个 channel 上 {@code basic.publish}，properties 里 {@code reply_to=amq.rabbitmq.reply-to}、
 *       {@code correlation_id=本请求 UUID}</li>
 *   <li>在阻塞队列上等一个 correlationId 匹配的投递</li>
 * </ol>
 *
 * <p>注意 replied 消息的 {@code reply_to} 属性在到达被调方时已经被 broker 改写为
 * {@code amq.rabbitmq.reply-to.<guid>}，客户端无需关心。
 */
@Component
public class RawAmqpRpcClient implements RpcTransport {

    /**
     * Jackson 3 转换器的 conversionHint 只认 {@link ParameterizedTypeReference}，
     * 传 Class 会被当成「没有类型提示」，结果反序列化成 LinkedHashMap。
     */
    private static final ParameterizedTypeReference<QuoteResponse> QUOTE_TYPE =
            new ParameterizedTypeReference<>() {
            };

    private final ConnectionFactory connectionFactory;
    private final MessageConverter converter;
    private final RpcClientProperties properties;

    public RawAmqpRpcClient(ConnectionFactory connectionFactory, MessageConverter converter,
            RpcClientProperties properties) {

        this.connectionFactory = connectionFactory;
        this.converter = converter;
        this.properties = properties;
    }

    @Override
    public QuoteResponse call(QuoteRequest request) {
        String correlationId = UUID.randomUUID().toString();
        long timeoutMs = this.properties.replyTimeout().toMillis();

        try (Connection connection = this.connectionFactory.createConnection();
                Channel channel = connection.createChannel(false)) {

            BlockingQueue<Delivery> inbox = new LinkedBlockingQueue<>();
            String consumerTag = channel.basicConsume(RpcNames.DIRECT_REPLY_TO, true,
                    new DefaultConsumer(channel) {
                        @Override
                        public void handleDelivery(String tag, Envelope envelope,
                                AMQP.BasicProperties basicProperties, byte[] body) {

                            inbox.add(new Delivery(basicProperties.getCorrelationId(), body));
                        }
                    });

            try {
                // 用 Spring 的转换器序列化，保证与另外三种模式字节级一致（content-type=application/json）
                byte[] payload = this.converter.toMessage(request, new MessageProperties()).getBody();
                AMQP.BasicProperties basicProperties = new AMQP.BasicProperties.Builder()
                        .replyTo(RpcNames.DIRECT_REPLY_TO)
                        .correlationId(correlationId)
                        .contentType(MessageProperties.CONTENT_TYPE_JSON)
                        .deliveryMode(1)          // 1=transient：RPC 请求不需要落盘
                        .build();

                channel.basicPublish("", RpcNames.REQUEST_QUEUE, basicProperties, payload);

                long deadline = System.nanoTime() + this.properties.replyTimeout().toNanos();
                while (true) {
                    long remain = deadline - System.nanoTime();
                    if (remain <= 0) {
                        throw new RpcTimeoutException("raw", timeoutMs);
                    }
                    Delivery delivery = inbox.poll(remain, TimeUnit.NANOSECONDS);
                    if (delivery == null) {
                        throw new RpcTimeoutException("raw", timeoutMs);
                    }
                    if (correlationId.equals(delivery.correlationId())) {
                        MessageProperties replyProperties = new MessageProperties();
                        replyProperties.setContentType(MessageProperties.CONTENT_TYPE_JSON);
                        Message replyMessage = new Message(delivery.body(), replyProperties);
                        return (QuoteResponse) ((SmartMessageConverter) this.converter)
                                .fromMessage(replyMessage, QUOTE_TYPE);
                    }
                    // correlationId 不匹配的（理论上不会出现，伪队列是连接私有的）丢弃继续等
                }
            }
            finally {
                channel.basicCancel(consumerTag);
            }
        }
        catch (RpcTimeoutException ex) {
            throw ex;
        }
        catch (Exception ex) {
            throw new RpcFailedException("raw", ex);
        }
    }

    private record Delivery(String correlationId, byte[] body) {
    }
}
