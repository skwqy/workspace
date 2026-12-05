package com.example.kafka.rpc.contract;

/**
 * RPC 相关的 Topic 名。Kafka 没有 RabbitMQ 那种 broker 侧临时队列，
 * 回复地址只能是一个（或一组）真实 Topic，见 README「三种模式」一节。
 */
public final class RpcTopics {

    /** 请求 Topic：调用方 → 被调方。 */
    public static final String REQUEST_TOPIC = "rpc.quote.request";

    /** 回复 Topic：被调方 → 调用方。所有模式共用，靠 correlationId 头区分归属。 */
    public static final String REPLY_TOPIC = "rpc.quote.reply";

    /** Spring Kafka 写入/读取的关联头（{@code kafka_correlationId}）。 */
    public static final String HDR_CORRELATION_ID = "kafka_correlationId";

    /** Spring Kafka 写入/读取的回复地址头（{@code kafka_replyTopic}）。 */
    public static final String HDR_REPLY_TOPIC = "kafka_replyTopic";

    private RpcTopics() {
    }
}
