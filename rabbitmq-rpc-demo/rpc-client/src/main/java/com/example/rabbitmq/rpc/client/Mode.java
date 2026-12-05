package com.example.rabbitmq.rpc.client;

import java.util.Locale;

/** 四种同步调用形态。 */
public enum Mode {

    /** Direct Reply-To + 共享回复消费者容器（Spring 默认路径）。 */
    DIRECT,

    /** Direct Reply-To + 每次调用临时 consume/cancel。 */
    TEMP,

    /** 命名回复队列 + 常驻监听容器。 */
    FIXED,

    /** 裸 AMQP Channel 手写。 */
    RAW;

    public static Mode from(String value) {
        try {
            return valueOf(value.trim().toUpperCase(Locale.ROOT));
        }
        catch (IllegalArgumentException ex) {
            throw new IllegalArgumentException("未知模式 '" + value + "'，可选值: direct|temp|fixed|raw");
        }
    }

    public String id() {
        return name().toLowerCase(Locale.ROOT);
    }
}
