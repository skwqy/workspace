package com.example.kafka.rpc.client;

import com.example.kafka.rpc.contract.QuoteResponse;

/** 一次同步调用的结果：回复 + 调用方视角的端到端耗时。超时/失败以异常表达（见 RpcExceptionAdvice）。 */
public record CallResult(Mode mode, QuoteResponse reply, double latencyMs) {
}
