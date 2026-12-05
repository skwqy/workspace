package com.example.kafka.rpc.client;

import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.when;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.status;

import java.math.BigDecimal;
import java.time.Instant;

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.springframework.http.MediaType;
import org.springframework.test.web.servlet.MockMvc;
import org.springframework.test.web.servlet.setup.MockMvcBuilders;

import com.example.kafka.rpc.contract.QuoteResponse;

/**
 * 不起 Spring 上下文，直接挂 controller + advice。四个协作者全部 mock。
 */
class QuoteControllerTest {

    private QuoteRpcService service;
    private MockMvc mockMvc;

    @BeforeEach
    void setUp() {
        this.service = mock(QuoteRpcService.class);
        RpcClientProperties properties = mock(RpcClientProperties.class);
        SharedReplyRegistry registry = mock(SharedReplyRegistry.class);
        LatencyRecorder recorder = mock(LatencyRecorder.class);
        when(properties.getReplyTimeout()).thenReturn(java.time.Duration.ofMillis(800));
        this.mockMvc = MockMvcBuilders.standaloneSetup(new QuoteController(this.service, properties, registry, recorder))
                .setControllerAdvice(new RpcExceptionAdvice())
                .build();
    }

    private static CallResult okResult(Mode mode) {
        QuoteResponse reply = new QuoteResponse("SKU-1", new BigDecimal("19.90"),
                new BigDecimal("59.70"), Instant.now(), 5, 1);
        return new CallResult(mode, reply, 6.0);
    }

    @Test
    void quoteReturnsCallResultForKnownMode() throws Exception {
        when(this.service.call(any(), eq(Mode.SHARED))).thenReturn(okResult(Mode.SHARED));

        this.mockMvc.perform(post("/api/quote?mode=shared")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":3}"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.mode").value("shared"))
                .andExpect(jsonPath("$.latencyMs").value(6.0))
                .andExpect(jsonPath("$.reply.sku").value("SKU-1"));
    }

    @Test
    void unknownModeIs400WithCandidates() throws Exception {
        this.mockMvc.perform(post("/api/quote?mode=temp")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":3}"))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.title").value("invalid_mode"))
                .andExpect(jsonPath("$.detail").value("未知模式 'temp'，可选值: replying|shared|raw"));
    }

    @Test
    void timeoutIs504() throws Exception {
        when(this.service.call(any(), any())).thenThrow(new RpcTimeoutException("等回复超时"));

        this.mockMvc.perform(post("/api/quote?mode=replying")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":3,\"delayMs\":2000}"))
                .andExpect(status().isGatewayTimeout())
                .andExpect(jsonPath("$.title").value("rpc_timeout"));
    }

    @Test
    void transportFailureIs502() throws Exception {
        when(this.service.call(any(), any())).thenThrow(new RpcFailedException("请求发送失败"));

        this.mockMvc.perform(post("/api/quote?mode=raw")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"sku\":\"SKU-1\",\"quantity\":3}"))
                .andExpect(status().isBadGateway())
                .andExpect(jsonPath("$.title").value("rpc_failed"));
    }

    @Test
    void missingBodyIs400() throws Exception {
        this.mockMvc.perform(post("/api/quote?mode=replying")
                        .contentType(MediaType.APPLICATION_JSON))
                .andExpect(status().isBadRequest());
    }
}
