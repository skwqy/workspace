package com.example.kafka.rpc.client;

import java.util.Locale;

/**
 * 三种同步调用形态。Kafka 没有 broker 侧临时队列，所以没有 RabbitMQ 版
 * {@code temp} 模式的对应物——每次调用真实建删 Topic 的代价（秒级、全集群元数据广播）
 * 让这个思路在 Kafka 上根本不可行，这正是两种 MQ 在 RPC 场景的差距之一。
 */
public enum Mode {

    /** Spring 官方封装 {@code ReplyingKafkaTemplate}：自动生成 correlationId、内置回复消费者。 */
    REPLYING,

    /** 手写同款：共享回复 Topic + 独立消费组，按 correlationId 对号入座（模板内部机制的展开版）。 */
    SHARED,

    /** 裸客户端：原生 KafkaProducer / KafkaConsumer，手工拼头、assign + seekToEnd + poll。 */
    RAW;

    /** JSON 序列化用小写（与请求参数一致）。 */
    @com.fasterxml.jackson.annotation.JsonValue
    public String id() {
        return name().toLowerCase(Locale.ROOT);
    }

    public static Mode from(String value) {
        try {
            return valueOf(value.trim().toUpperCase(Locale.ROOT));
        }
        catch (IllegalArgumentException ex) {
            throw new IllegalArgumentException("未知模式 '" + value + "'，可选值: replying|shared|raw");
        }
    }
}
