package com.example.rabbitmq.rpc.client.classic;

/** 调用方在超时时间内没收到回复。 */
public class RpcTimeoutException extends RuntimeException {

    private final String mode;
    private final long timeoutMs;

    public RpcTimeoutException(String mode, long timeoutMs) {
        super("模式 " + mode + " 在 " + timeoutMs + "ms 内没有收到回复");
        this.mode = mode;
        this.timeoutMs = timeoutMs;
    }

    public String getMode() {
        return this.mode;
    }

    public long getTimeoutMs() {
        return this.timeoutMs;
    }
}
