package com.example.kafka.rpc.client;

/** 发送或等待过程中的失败（非超时）。HTTP 层映射为 502。 */
public class RpcFailedException extends RuntimeException {

    public RpcFailedException(String message) {
        super(message);
    }

    public RpcFailedException(String message, Throwable cause) {
        super(message, cause);
    }
}
