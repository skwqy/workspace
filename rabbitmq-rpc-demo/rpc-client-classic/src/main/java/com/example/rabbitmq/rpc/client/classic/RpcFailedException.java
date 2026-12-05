package com.example.rabbitmq.rpc.client.classic;

/** 传输层失败（连接断、channel 关、序列化错等），与「超时」区分开。 */
public class RpcFailedException extends RuntimeException {

    private final String mode;

    public RpcFailedException(String mode, Throwable cause) {
        super("模式 " + mode + " 调用失败: " + cause.getMessage(), cause);
        this.mode = mode;
    }

    public String getMode() {
        return this.mode;
    }
}
