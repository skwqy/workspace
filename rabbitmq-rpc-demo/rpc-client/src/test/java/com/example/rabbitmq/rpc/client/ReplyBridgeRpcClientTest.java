package com.example.rabbitmq.rpc.client;

import java.math.BigDecimal;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.QuoteResponse;
import com.example.rabbitmq.rpc.contract.RpcNames;
import com.rabbitmq.client.AMQP;
import com.rabbitmq.client.Channel;
import com.rabbitmq.client.DefaultConsumer;
import com.rabbitmq.client.Envelope;

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.mockito.ArgumentCaptor;

import org.springframework.amqp.core.Message;
import org.springframework.amqp.core.MessageProperties;
import org.springframework.amqp.rabbit.connection.Connection;
import org.springframework.amqp.rabbit.connection.ConnectionFactory;
import org.springframework.amqp.support.converter.JacksonJsonMessageConverter;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.anyBoolean;
import static org.mockito.ArgumentMatchers.anyString;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.times;
import static org.mockito.Mockito.timeout;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

/**
 * 不连 broker：mock 出 Connection/Channel，验证 bridge 模式的三个关键行为——
 * 回复由“另一条线程”完成等待中的调用；常驻订阅只 basicConsume 一次；超时抛 RpcTimeoutException。
 */
class ReplyBridgeRpcClientTest {

    private final RpcClientProperties properties = new RpcClientProperties(Duration.ofMillis(800), "rpc.quote.reply.client-a");
    private final JacksonJsonMessageConverter converter = new JacksonJsonMessageConverter();

    private ConnectionFactory connectionFactory;
    private Connection connection;
    private Channel channel;
    private ReplyBridgeRpcClient client;

    private final AtomicReference<DefaultConsumer> consumer = new AtomicReference<>();
    private final CountDownLatch subscribed = new CountDownLatch(1);

    @BeforeEach
    void setUp() throws Exception {
        this.connectionFactory = mock(ConnectionFactory.class);
        this.connection = mock(Connection.class);
        this.channel = mock(Channel.class);
        when(this.connectionFactory.createConnection()).thenReturn(this.connection);
        when(this.connection.createChannel(false)).thenReturn(this.channel);
        when(this.channel.isOpen()).thenReturn(true);
        when(this.channel.basicConsume(anyString(), anyBoolean(), any(DefaultConsumer.class))).thenAnswer(invocation -> {
            this.consumer.set((DefaultConsumer) invocation.getArgument(2));
            this.subscribed.countDown();
            return "consumer-tag-1";
        });
        this.client = new ReplyBridgeRpcClient(this.connectionFactory, this.converter, this.properties);
    }

    @Test
    void replyDeliveredByIoThreadCompletesTheWaitingCall() throws Exception {
        QuoteResponse expected = new QuoteResponse("SKU-1", 3, new BigDecimal("2.50"),
                new BigDecimal("7.50"), "srv-1", 1);
        byte[] body = this.converter.toMessage(expected, new MessageProperties()).getBody();

        try (ExecutorService executor = Executors.newVirtualThreadPerTaskExecutor()) {
            Future<QuoteResponse> future = executor.submit(() -> this.client.call(new QuoteRequest("SKU-1", 3)));

            assertTrue(this.subscribed.await(2, TimeUnit.SECONDS));
            ArgumentCaptor<AMQP.BasicProperties> sent = ArgumentCaptor.forClass(AMQP.BasicProperties.class);
            verify(this.channel, timeout(2000)).basicPublish(eq(""), eq(RpcNames.REQUEST_QUEUE), sent.capture(), any());

            // 模拟 AMQP I/O 线程：带着请求里的 correlationId 投递回复
            AMQP.BasicProperties replyProps = new AMQP.BasicProperties.Builder()
                    .correlationId(sent.getValue().getCorrelationId())
                    .contentType(MessageProperties.CONTENT_TYPE_JSON)
                    .build();
            this.consumer.get().handleDelivery("consumer-tag-1",
                    new Envelope(1, false, "", RpcNames.DIRECT_REPLY_TO), replyProps, body);

            assertEquals(expected, future.get(2, TimeUnit.SECONDS));
        }
        assertEquals(0, this.client.pendingCount());
    }

    @Test
    void timeoutThrowsAndTheStandingSubscriptionIsReused() throws Exception {
        try (ExecutorService executor = Executors.newVirtualThreadPerTaskExecutor()) {
            Future<?> first = executor.submit(() -> this.client.call(new QuoteRequest("SKU-1", 3)));
            assertTrue(this.subscribed.await(2, TimeUnit.SECONDS));

            ExecutionException failure = assertThrows(ExecutionException.class, () -> first.get(2, TimeUnit.SECONDS));
            assertInstanceOf(RpcTimeoutException.class, failure.getCause());

            // 第二次调用复用同一个常驻订阅，不再 basicConsume（区别于 raw 模式的每次现订阅）
            Future<?> second = executor.submit(() -> this.client.call(new QuoteRequest("SKU-1", 3)));
            assertThrows(ExecutionException.class, () -> second.get(2, TimeUnit.SECONDS));
            verify(this.channel, times(1)).basicConsume(anyString(), anyBoolean(), any(DefaultConsumer.class));
            verify(this.channel, times(2)).basicPublish(eq(""), eq(RpcNames.REQUEST_QUEUE), any(), any());
        }
        assertEquals(0, this.client.pendingCount());
    }

    @Test
    void closeReleasesChannelAndConnection() throws Exception {
        try (ExecutorService executor = Executors.newVirtualThreadPerTaskExecutor()) {
            // 先发起一次调用，让常驻订阅真正建立（channel 是懒创建的）
            Future<?> inFlight = executor.submit(() -> this.client.call(new QuoteRequest("SKU-1", 3)));
            assertTrue(this.subscribed.await(2, TimeUnit.SECONDS));

            this.client.close();
            verify(this.channel).close();
            verify(this.connection).close();

            // 关闭后这个在途调用等不到回复，按超时结束
            assertThrows(ExecutionException.class, () -> inFlight.get(3, TimeUnit.SECONDS));
        }
        assertEquals(0, this.client.pendingCount());
    }
}
