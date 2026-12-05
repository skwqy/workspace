package com.example.rabbitmq.rpc.server;

import com.example.rabbitmq.rpc.contract.RpcNames;

import org.springframework.amqp.core.Queue;
import org.springframework.amqp.core.QueueBuilder;
import org.springframework.amqp.support.converter.JacksonJsonMessageConverter;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;

/**
 * 被调方拓扑与序列化配置。
 *
 * <p>{@code RabbitAdmin} 会在连接建立后自动声明容器里所有 {@code Declarable} Bean，
 * 所以这里只声明队列即可，不需要手写 admin.declareQueue()。
 */
@Configuration
public class ServerConfig {

    /** 请求队列：持久化 + 死信兜底（业务异常被拒绝时不至于静默丢消息）。 */
    @Bean
    Queue quoteRequestQueue() {
        return QueueBuilder.durable(RpcNames.REQUEST_QUEUE)
                .deadLetterExchange("")                                   // 默认交换机
                .deadLetterRoutingKey(RpcNames.REQUEST_QUEUE + ".dlq")
                .build();
    }

    @Bean
    Queue quoteRequestDlq() {
        return QueueBuilder.durable(RpcNames.REQUEST_QUEUE + ".dlq").build();
    }

    /**
     * Jackson 3 的 JSON 转换器（Spring AMQP 4.x 起用 {@code JacksonJsonMessageConverter}，
     * 旧的 {@code Jackson2JsonMessageConverter} 对应 Jackson 2，已不是默认选择）。
     *
     * <p>Boot 会把容器里唯一的 {@code MessageConverter} 同时装配给
     * {@code RabbitTemplate} 与监听容器工厂，因此两边序列化格式天然一致。
     */
    @Bean
    JacksonJsonMessageConverter jsonMessageConverter() {
        return new JacksonJsonMessageConverter();
    }
}
