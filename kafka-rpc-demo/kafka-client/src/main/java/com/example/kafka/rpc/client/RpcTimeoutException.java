package com.example.kafka.rpc.client;

/** 等回复超时。HTTP 层映射为 504。 */
public class RpcTimeoutException extends RuntimeException {

    public RpcTimeoutException(String message) {
        super(message);
    }
}
