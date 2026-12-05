package com.example.rabbitmq.rpc.client;

import java.math.BigDecimal;
import java.time.Duration;

import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.QuoteResponse;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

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

    private QuoteRpcService rpcService;
    private MockMvc mockMvc;

    @BeforeEach
    void setUp() {
        this.rpcService = mock(QuoteRpcService.class);
        RpcClientProperties properties = new RpcClientProperties(Duration.ofMillis(800), "rpc.quote.reply.client-a");
        this.mockMvc = MockMvcBuilders
                .standaloneSetup(new QuoteController(this.rpcService, new LatencyRecorder(), properties))
                .setControllerAdvice(new RpcExceptionAdvice())
                .build();
    }

    @Test
    void successReturnsReplyAndLatency() throws Exception {
        QuoteResponse reply = new QuoteResponse("SKU-1", 3, new BigDecimal("120.00"),
                new BigDecimal("360.00"), "server-1/main", 2L);
        when(this.rpcService.call(any(QuoteRequest.class), eq(Mode.DIRECT)))
                .thenReturn(new CallResult(Mode.DIRECT, reply, 3.456));

        this.mockMvc.perform(post("/api/quote").param("mode", "direct")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":3}"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.mode").value("direct"))
                .andExpect(jsonPath("$.latencyMs").value(3.456))
                .andExpect(jsonPath("$.reply.total").value(360.00));
    }

    @Test
    void timeoutMapsTo504() throws Exception {
        when(this.rpcService.call(any(QuoteRequest.class), eq(Mode.DIRECT)))
                .thenThrow(new RpcTimeoutException("direct", 800));

        this.mockMvc.perform(post("/api/quote").param("mode", "direct")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":1,\"delayMs\":2000}"))
                .andExpect(status().isGatewayTimeout())
                .andExpect(jsonPath("$.error").value("timeout"))
                .andExpect(jsonPath("$.mode").value("direct"));
    }

    @Test
    void transportFailureMapsTo502() throws Exception {
        when(this.rpcService.call(any(QuoteRequest.class), eq(Mode.RAW)))
                .thenThrow(new RpcFailedException("raw", new IllegalStateException("connection refused")));

        this.mockMvc.perform(post("/api/quote").param("mode", "raw")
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
                .andExpect(jsonPath("$.directReplyTo").value("amq.rabbitmq.reply-to"));
    }
}
