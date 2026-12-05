package com.example.rabbitmq.rpc.client;

import java.util.Locale;

/** 五种同步调用形态。 */
public enum Mode {

    /** Direct Reply-To + 共享回复消费者容器（Spring 默认路径）。 */
    DIRECT,

    /** Direct Reply-To + 每次调用临时 consume/cancel。 */
    TEMP,

    /** 命名回复队列 + 常驻监听容器。 */
    FIXED,

    /** 裸 AMQP Channel 手写。 */
    RAW,

    /** 手写骨架 ReplyBridge + 常驻订阅 channel：附录 E「异步转同步」模式的完整实例。 */
    BRIDGE;

    public static Mode from(String value) {
        try {
            return valueOf(value.trim().toUpperCase(Locale.ROOT));
        }
        catch (IllegalArgumentException ex) {
            throw new IllegalArgumentException("未知模式 '" + value + "'，可选值: direct|temp|fixed|raw|bridge");
        }
    }

    public String id() {
        return name().toLowerCase(Locale.ROOT);
    }
}
