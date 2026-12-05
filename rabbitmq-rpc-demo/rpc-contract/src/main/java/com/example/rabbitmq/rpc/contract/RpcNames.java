package com.example.rabbitmq.rpc.contract;

/**
 * 同步调用链路上的名字常量。
 *
 * <p>刻意只用默认交换机（exchange 名为空串）直接按队列名投递：
 * RPC 是点对点语义，不需要路由表达力，多一层 exchange 只会让拓扑更难核对。
 */
public final class RpcNames {

    /** 请求队列：被调方监听它。 */
    public static final String REQUEST_QUEUE = "rpc.quote.request";

    /**
     * 固定回复队列（模式三用）。
     *
     * <p>注意：固定回复队列必须是「每个调用方实例一个」，不能多实例共用一个，
     * 否则 A 实例可能收到 B 实例的回复。生产上一般拼上实例名，例如
     * {@code rpc.quote.reply.<instance-id>}。
     */
    public static final String FIXED_REPLY_QUEUE = "rpc.quote.reply.client-a";

    /**
     * 经典调用方（rpc-client-classic）的固定回复队列。
     *
     * <p>与 {@link #FIXED_REPLY_QUEUE} 是两个不同的名字：两个调用方同时运行时各收各的回复，
     * 正好用来验证「命名回复队列必须一实例一个」。
     */
    public static final String FIXED_REPLY_QUEUE_CLASSIC = "rpc.quote.reply.client-classic";

    /**
     * AMQP 0-9-1 的 Direct Reply-To 伪队列地址，由 RabbitMQ 约定，不是真实队列。
     *
     * <p>客户端把 {@code reply_to} 写成它，broker 会在 channel 上把这个属性改写成
     * 本连接专属的 {@code amq.rabbitmq.reply-to.<guid>}（见 rabbit_channel:override_reply_to/2）。
     */
    public static final String DIRECT_REPLY_TO = "amq.rabbitmq.reply-to";

    private RpcNames() {
    }
}
