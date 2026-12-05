package com.example.rabbitmq.rpc.client.classic;

import java.util.Locale;

/** 四种「经典 sendAndReceive」写法。 */
public enum Mode {

    /** {@code convertSendAndReceive(routingKey, Object)}：传对象、收对象，回复类型靠服务端写入的 {@code __TypeId__} 头。 */
    CONVERT,

    /** {@code sendAndReceive(routingKey, Message)}：传 Message、收 Message，自己决定按什么类型反序列化。 */
    MESSAGE,

    /** 命名回复队列 + 常驻监听容器（同样用 convertSendAndReceive 发起）。 */
    FIXED,

    /** 临时回复队列：每次调用 queueDeclare 一个服务端命名的独占队列（Direct Reply-To 出现之前的老办法）。 */
    TEMP_QUEUE;

    public static Mode from(String value) {
        try {
            return valueOf(value.trim().toUpperCase(Locale.ROOT));
        }
        catch (IllegalArgumentException ex) {
            throw new IllegalArgumentException("未知模式 '" + value + "'，可选值: convert|message|fixed|temp_queue");
        }
    }

    public String id() {
        return name().toLowerCase(Locale.ROOT);
    }
}
