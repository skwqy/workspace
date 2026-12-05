package com.example.rabbitmq.rpc.client.classic;

import java.math.BigDecimal;
import java.time.Duration;
import java.util.LinkedHashMap;

import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.QuoteResponse;
import com.example.rabbitmq.rpc.contract.RpcNames;

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import org.mockito.ArgumentCaptor;

import org.springframework.amqp.core.Message;
import org.springframework.amqp.core.MessageProperties;
import org.springframework.amqp.rabbit.core.RabbitTemplate;
import org.springframework.amqp.support.converter.JacksonJsonMessageConverter;
import org.springframework.boot.amqp.autoconfigure.RabbitProperties;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.never;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

/**
 * 不连 broker：只验证每种模式确实落到对应的 sendAndReceive 入口，以及「null 回复 = 超时」。
 */
class ClassicQuoteClientTest {

    private static final QuoteRequest REQUEST = new QuoteRequest("SKU-1", 2);

    private final RabbitTemplate directTemplate = mock(RabbitTemplate.class);
    private final RabbitTemplate fixedReplyTemplate = mock(RabbitTemplate.class);
    private final RabbitTemplate tempQueueTemplate = mock(RabbitTemplate.class);

    private final RabbitProperties rabbitProperties = new RabbitProperties();

    private ClassicQuoteClient client;

    @BeforeEach
    void setUp() {
        this.rabbitProperties.getTemplate().setReplyTimeout(Duration.ofMillis(800));
        this.client = new ClassicQuoteClient(this.directTemplate, this.fixedReplyTemplate, this.tempQueueTemplate,
                new JacksonJsonMessageConverter(QuoteResponse.class.getPackageName()), new LatencyRecorder(),
                this.rabbitProperties);
    }

    @Test
    void convertModeCallsConvertSendAndReceiveOnDirectTemplate() {
        QuoteResponse reply = sampleReply();
        when(this.directTemplate.convertSendAndReceive(eq(RpcNames.REQUEST_QUEUE), any(QuoteRequest.class)))
                .thenReturn(reply);

        CallResult result = this.client.call(REQUEST, Mode.CONVERT);

        assertThat(result.reply().body()).isEqualTo(reply);
        assertThat(result.reply().typeId()).isNull();
        assertThat(result.latencyMs()).isGreaterThanOrEqualTo(0.0);
    }

    @Test
    void fixedAndTempQueueModesUseTheirOwnTemplate() {
        QuoteResponse reply = sampleReply();
        when(this.fixedReplyTemplate.convertSendAndReceive(eq(RpcNames.REQUEST_QUEUE), any(QuoteRequest.class)))
                .thenReturn(reply);
        when(this.tempQueueTemplate.convertSendAndReceive(eq(RpcNames.REQUEST_QUEUE), any(QuoteRequest.class)))
                .thenReturn(reply);

        assertThat(this.client.call(REQUEST, Mode.FIXED).reply().body()).isEqualTo(reply);
        assertThat(this.client.call(REQUEST, Mode.TEMP_QUEUE).reply().body()).isEqualTo(reply);
        verify(this.directTemplate, never())
                .convertSendAndReceive(eq(RpcNames.REQUEST_QUEUE), any(QuoteRequest.class));
    }

    @Test
    void messageModeSendsRawMessageAndDecodesWithLocalType() {
        when(this.directTemplate.sendAndReceive(eq(RpcNames.REQUEST_QUEUE), any(Message.class)))
                .thenReturn(jsonReply("{\"sku\":\"SKU-1\",\"quantity\":2,\"unitPrice\":120.00,\"total\":240.00,"
                        + "\"servedBy\":\"server-1/main\",\"serviceMs\":1}", QuoteResponse.class.getName()));

        CallResult result = this.client.call(REQUEST, Mode.MESSAGE);

        assertThat(result.reply().body().total()).isEqualByComparingTo("240.00");
        assertThat(result.reply().typeId()).isEqualTo(QuoteResponse.class.getName());
    }

    @Test
    void messageModeLeavesReplyToEmptyForTemplateToFill() {
        when(this.directTemplate.sendAndReceive(eq(RpcNames.REQUEST_QUEUE), any(Message.class)))
                .thenReturn(null);

        assertThatThrownBy(() -> this.client.call(REQUEST, Mode.MESSAGE)).isInstanceOf(RpcTimeoutException.class);

        ArgumentCaptor<Message> captor = ArgumentCaptor.forClass(Message.class);
        verify(this.directTemplate).sendAndReceive(eq(RpcNames.REQUEST_QUEUE), captor.capture());
        assertThat(captor.getValue().getMessageProperties().getReplyTo()).isNull();
        assertThat(captor.getValue().getMessageProperties().getContentType()).isEqualTo("application/json");
        assertThat(new String(captor.getValue().getBody())).contains("\"quantity\":2");
    }

    @Test
    void nullReplyMeansTimeout() {
        when(this.directTemplate.convertSendAndReceive(eq(RpcNames.REQUEST_QUEUE), any(QuoteRequest.class)))
                .thenReturn(null);

        assertThatThrownBy(() -> this.client.call(REQUEST, Mode.CONVERT))
                .isInstanceOf(RpcTimeoutException.class)
                .hasMessageContaining("800ms");
    }

    @Test
    void unexpectedReplyTypeIsTransportError() {
        when(this.directTemplate.convertSendAndReceive(eq(RpcNames.REQUEST_QUEUE), any(QuoteRequest.class)))
                .thenReturn(new LinkedHashMap<String, Object>());

        assertThatThrownBy(() -> this.client.call(REQUEST, Mode.CONVERT))
                .isInstanceOf(RpcFailedException.class)
                .hasMessageContaining("LinkedHashMap");
    }

    @Test
    void converterExceptionIsWrappedAsTransportError() {
        when(this.directTemplate.convertSendAndReceive(eq(RpcNames.REQUEST_QUEUE), any(QuoteRequest.class)))
                .thenThrow(new IllegalArgumentException("not in the trusted packages"));

        assertThatThrownBy(() -> this.client.call(REQUEST, Mode.CONVERT))
                .isInstanceOf(RpcFailedException.class)
                .hasCauseInstanceOf(IllegalArgumentException.class);
    }

    @Test
    void localDecodeDoesNotNeedTrustedPackage() {
        // 转换器不信任任何业务包：按 __TypeId__ 反序列化会失败，但 MESSAGE 模式在本地给出类型，照常成功
        JacksonJsonMessageConverter untrusted = new JacksonJsonMessageConverter();
        ClassicQuoteClient strictClient = new ClassicQuoteClient(this.directTemplate, this.fixedReplyTemplate,
                this.tempQueueTemplate, untrusted, new LatencyRecorder(), this.rabbitProperties);
        Message reply = jsonReply("{\"sku\":\"SKU-1\",\"quantity\":2,\"unitPrice\":1.00,\"total\":2.00,"
                + "\"servedBy\":\"s\",\"serviceMs\":1}", QuoteResponse.class.getName());
        when(this.directTemplate.sendAndReceive(eq(RpcNames.REQUEST_QUEUE), any(Message.class))).thenReturn(reply);

        assertThat(strictClient.call(REQUEST, Mode.MESSAGE).reply().body().sku()).isEqualTo("SKU-1");
        assertThatThrownBy(() -> untrusted.fromMessage(reply))
                .hasMessageContaining("not in the trusted packages");
    }

    @Test
    void modeParsingIsCaseInsensitiveAndValidated() {
        assertThat(Mode.from(" Convert")).isEqualTo(Mode.CONVERT);
        assertThat(Mode.from("temp_queue")).isEqualTo(Mode.TEMP_QUEUE);
        assertThat(Mode.TEMP_QUEUE.id()).isEqualTo("temp_queue");
        assertThatThrownBy(() -> Mode.from("nope"))
                .isInstanceOf(IllegalArgumentException.class)
                .hasMessageContaining("convert|message|fixed|temp_queue");
    }

    private static Message jsonReply(String json, String typeId) {
        MessageProperties properties = new MessageProperties();
        properties.setContentType("application/json");
        properties.setHeader("__TypeId__", typeId);
        return new Message(json.getBytes(), properties);
    }

    private static QuoteResponse sampleReply() {
        return new QuoteResponse("SKU-1", 2, new BigDecimal("120.00"), new BigDecimal("240.00"), "server-1/main", 1L);
    }
}
