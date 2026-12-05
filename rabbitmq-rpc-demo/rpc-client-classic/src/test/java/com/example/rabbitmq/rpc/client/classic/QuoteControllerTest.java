package com.example.rabbitmq.rpc.client.classic;

import java.math.BigDecimal;

import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.QuoteResponse;

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import org.springframework.boot.amqp.autoconfigure.RabbitProperties;
import org.springframework.http.MediaType;
import org.springframework.test.web.servlet.MockMvc;
import org.springframework.test.web.servlet.setup.MockMvcBuilders;

import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.when;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.status;

/**
 * 只验证「传输失败如何变成 HTTP 语义」，不连 broker。
 */
class QuoteControllerTest {

    private ClassicQuoteClient client;
    private MockMvc mockMvc;

    @BeforeEach
    void setUp() {
        this.client = mock(ClassicQuoteClient.class);
        RabbitProperties rabbitProperties = new RabbitProperties();
        rabbitProperties.getTemplate().setReplyTimeout(java.time.Duration.ofMillis(800));
        this.mockMvc = MockMvcBuilders
                .standaloneSetup(new QuoteController(this.client, new LatencyRecorder(), rabbitProperties,
                        new RpcSettings("rpc.quote.reply.client-classic", "com.example.rabbitmq.rpc.contract")))
                .setControllerAdvice(new RpcExceptionAdvice())
                .build();
    }

    @Test
    void successReturnsReplyAndLatency() throws Exception {
        QuoteResponse reply = new QuoteResponse("SKU-1", 3, new BigDecimal("120.00"),
                new BigDecimal("360.00"), "server-1/main", 2L);
        when(this.client.call(any(QuoteRequest.class), eq(Mode.CONVERT)))
                .thenReturn(new CallResult(Mode.CONVERT, new RpcReply(reply, null), 3.456));

        this.mockMvc.perform(post("/api/quote").param("mode", "convert")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":3}"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.mode").value("convert"))
                .andExpect(jsonPath("$.latencyMs").value(3.456))
                .andExpect(jsonPath("$.reply.total").value(360.00))
                .andExpect(jsonPath("$.replyTypeId").doesNotExist());
    }

    @Test
    void defaultModeIsConvert() throws Exception {
        when(this.client.call(any(QuoteRequest.class), eq(Mode.CONVERT)))
                .thenReturn(new CallResult(Mode.CONVERT,
                        new RpcReply(new QuoteResponse("SKU-1", 1, BigDecimal.TEN, BigDecimal.TEN, "s", 1L), null), 1.0));

        this.mockMvc.perform(post("/api/quote")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":1}"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.mode").value("convert"));
    }

    @Test
    void messageModeExposesTypeIdHeader() throws Exception {
        QuoteResponse reply = new QuoteResponse("SKU-1", 1, BigDecimal.TEN, BigDecimal.TEN, "s", 1L);
        when(this.client.call(any(QuoteRequest.class), eq(Mode.MESSAGE)))
                .thenReturn(new CallResult(Mode.MESSAGE,
                        new RpcReply(reply, QuoteResponse.class.getName()), 4.0));

        this.mockMvc.perform(post("/api/quote").param("mode", "message")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":1}"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.replyTypeId").value("com.example.rabbitmq.rpc.contract.QuoteResponse"));
    }

    @Test
    void timeoutMapsTo504() throws Exception {
        when(this.client.call(any(QuoteRequest.class), eq(Mode.TEMP_QUEUE)))
                .thenThrow(new RpcTimeoutException("temp_queue", 800));

        this.mockMvc.perform(post("/api/quote").param("mode", "temp_queue")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":1,\"delayMs\":2000}"))
                .andExpect(status().isGatewayTimeout())
                .andExpect(jsonPath("$.error").value("timeout"))
                .andExpect(jsonPath("$.mode").value("temp_queue"));
    }

    @Test
    void transportFailureMapsTo502() throws Exception {
        when(this.client.call(any(QuoteRequest.class), eq(Mode.CONVERT)))
                .thenThrow(new RpcFailedException("convert",
                        new IllegalArgumentException("not in the trusted packages")));

        this.mockMvc.perform(post("/api/quote").param("mode", "convert")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":1}"))
                .andExpect(status().isBadGateway())
                .andExpect(jsonPath("$.error").value("transport_error"));
    }

    @Test
    void unknownModeMapsTo400() throws Exception {
        this.mockMvc.perform(post("/api/quote").param("mode", "nope")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":1}"))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").value("bad_request"));
    }

    @Test
    void infoExposesTimeoutAndQueues() throws Exception {
        this.mockMvc.perform(get("/api/info"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.replyTimeoutMs").value(800))
                .andExpect(jsonPath("$.requestQueue").value("rpc.quote.request"))
                .andExpect(jsonPath("$.fixedReplyQueue").value("rpc.quote.reply.client-classic"))
                .andExpect(jsonPath("$.trustedPackage").value("com.example.rabbitmq.rpc.contract"))
                .andExpect(jsonPath("$.modes.length()").value(4));
    }
}
