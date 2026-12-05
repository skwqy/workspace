package com.example.rabbitmq.rpc.client.classic;

/** 一次同步调用的结果：回复 + 调用方视角的端到端耗时。 */
public record CallResult(Mode mode, RpcReply reply, double latencyMs) {
}
