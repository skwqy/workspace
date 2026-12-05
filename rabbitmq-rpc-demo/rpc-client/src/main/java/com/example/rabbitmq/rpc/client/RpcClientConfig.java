package com.example.rabbitmq.rpc.client;

import org.springframework.amqp.core.AcknowledgeMode;
import org.springframework.amqp.core.Queue;
import org.springframework.amqp.core.QueueBuilder;
import org.springframework.amqp.rabbit.connection.ConnectionFactory;
import org.springframework.amqp.rabbit.core.RabbitTemplate;
import org.springframework.amqp.rabbit.listener.SimpleMessageListenerContainer;
import org.springframework.amqp.support.converter.JacksonJsonMessageConverter;
import org.springframework.amqp.support.converter.MessageConverter;
import org.springframework.boot.context.properties.EnableConfigurationProperties;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;

/**
 * 三种基于 Spring 的同步调用形态，共用同一个 {@link ConnectionFactory} 与同一套序列化。
 *
 * <ol>
 *   <li>{@code directReplyToTemplate}：Direct Reply-To + 共享回复消费者容器（Spring 默认最优路径）</li>
 *   <li>{@code tempConsumerTemplate}：Direct Reply-To + 每次调用临时 consume/cancel</li>
 *   <li>{@code fixedReplyTemplate}：命名回复队列 + 常驻监听容器（老方案，需要自己保证队列唯一）</li>
 * </ol>
 */
@Configuration
@EnableConfigurationProperties(RpcClientProperties.class)
public class RpcClientConfig {

    @Bean
    JacksonJsonMessageConverter jsonMessageConverter() {
        return new JacksonJsonMessageConverter();
    }

    /**
     * 模式一：Direct Reply-To，Spring 用一个 {@code DirectReplyToMessageListenerContainer}
     * 维护若干「已在 amq.rabbitmq.reply-to 上订阅」的 channel，调用时借一个、用完归还。
     */
    @Bean
    RabbitTemplate directReplyToTemplate(ConnectionFactory connectionFactory, MessageConverter converter,
            RpcClientProperties properties) {

        return newTemplate(connectionFactory, converter, properties);
    }

    /**
     * 模式二：同样是 Direct Reply-To，但关掉共享容器。
     *
     * <p>Spring 会走 {@code doSendAndReceiveWithTemporary}：每次调用
     * 在本次 channel 上 basicConsume、发消息、等回复、basicCancel。能直观看到
     * 「多一次 consume 往返」的代价。
     */
    @Bean
    RabbitTemplate tempConsumerTemplate(ConnectionFactory connectionFactory, MessageConverter converter,
            RpcClientProperties properties) {

        RabbitTemplate template = newTemplate(connectionFactory, converter, properties);
        template.setUseDirectReplyToContainer(false);
        return template;
    }

    /**
     * 模式三：固定回复队列。模板必须同时作为监听器挂在容器上，
     * 否则 {@code doSendAndReceiveWithFixed} 会直接断言失败（isListener=false）。
     */
    @Bean
    RabbitTemplate fixedReplyTemplate(ConnectionFactory connectionFactory, MessageConverter converter,
            RpcClientProperties properties) {

        RabbitTemplate template = newTemplate(connectionFactory, converter, properties);
        // Spring AMQP 4.x 用 setReplyAddress(String) 取代了旧的 setReplyQueue(Queue)；
        // 传纯队列名即走默认交换机，传 exchange/routingKey 则走显式交换机
        template.setReplyAddress(properties.fixedReplyQueue());
        return template;
    }

    @Bean
    Queue fixedReplyQueue(RpcClientProperties properties) {
        return QueueBuilder.durable(properties.fixedReplyQueue()).build();
    }

    @Bean
    SimpleMessageListenerContainer fixedReplyListenerContainer(ConnectionFactory connectionFactory,
            RabbitTemplate fixedReplyTemplate, RpcClientProperties properties) {

        SimpleMessageListenerContainer container = new SimpleMessageListenerContainer(connectionFactory);
        container.setQueueNames(properties.fixedReplyQueue());
        container.setMessageListener(fixedReplyTemplate);   // 回复由模板按 correlationId 分发给等待者
        container.setAcknowledgeMode(AcknowledgeMode.AUTO);
        container.setBeanName("fixedReplyListenerContainer");
        return container;
    }

    private RabbitTemplate newTemplate(ConnectionFactory connectionFactory, MessageConverter converter,
            RpcClientProperties properties) {

        RabbitTemplate template = new RabbitTemplate(connectionFactory);
        template.setMessageConverter(converter);
        template.setReplyTimeout(properties.replyTimeout().toMillis());
        return template;
    }
}
