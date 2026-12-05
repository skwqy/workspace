package com.example.rabbitmq.rpc.client;

import com.example.rabbitmq.rpc.contract.QuoteResponse;

/** 一次同步调用的结果：回复 + 调用方视角的端到端耗时。 */
public record CallResult(Mode mode, QuoteResponse reply, double latencyMs) {
}
