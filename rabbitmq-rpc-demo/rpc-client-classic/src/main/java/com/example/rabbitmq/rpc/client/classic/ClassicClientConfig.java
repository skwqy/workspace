package com.example.rabbitmq.rpc.client.classic;

import com.example.rabbitmq.rpc.contract.QuoteResponse;
import com.example.rabbitmq.rpc.contract.RpcNames;

import org.springframework.amqp.core.AcknowledgeMode;
import org.springframework.amqp.core.Queue;
import org.springframework.amqp.core.QueueBuilder;
import org.springframework.amqp.rabbit.connection.ConnectionFactory;
import org.springframework.amqp.rabbit.core.RabbitTemplate;
import org.springframework.amqp.rabbit.listener.SimpleMessageListenerContainer;
import org.springframework.amqp.support.converter.JacksonJsonMessageConverter;
import org.springframework.boot.amqp.autoconfigure.RabbitTemplateConfigurer;
import org.springframework.boot.context.properties.EnableConfigurationProperties;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;

/**
 * 三个 {@link RabbitTemplate}，全部经 Boot 的 {@link RabbitTemplateConfigurer} 装配。
 *
 * <p>好处是 {@code spring.rabbitmq.template.reply-timeout} 等属性对自建模板同样生效，
 * 不用再手写 {@code setReplyTimeout(...)}。回复地址的差异只由最后那一行决定。
 */
@Configuration
@EnableConfigurationProperties(RpcSettings.class)
public class ClassicClientConfig {

    /**
     * JSON 转换器。{@link Mode#CONVERT} 收回复时没有类型信息可用，
     * 只能按服务端写进 {@code __TypeId__} 头的类名反序列化，所以必须显式信任契约所在的包。
     * （Spring 默认只信 {@code java.util} 与 {@code java.lang}。）
     */
    @Bean
    JacksonJsonMessageConverter jsonMessageConverter(RpcSettings settings) {
        String trustedPackage = settings.trustedPackage();
        return trustedPackage.isEmpty() ? new JacksonJsonMessageConverter()
                : new JacksonJsonMessageConverter(trustedPackage);
    }

    /**
     * 不设 replyAddress：Spring 首次调用时探测到 broker 支持 Direct Reply-To，自动走共享容器。
     * {@link Mode#CONVERT} 与 {@link Mode#MESSAGE} 共用它。
     */
    @Bean
    RabbitTemplate directTemplate(RabbitTemplateConfigurer configurer, ConnectionFactory connectionFactory) {
        RabbitTemplate template = new RabbitTemplate(connectionFactory);
        configurer.configure(template, connectionFactory);
        return template;
    }

    /** {@link Mode#FIXED}：回复回到命名队列；模板必须同时作为监听器挂在容器上。 */
    @Bean
    RabbitTemplate fixedReplyTemplate(RabbitTemplateConfigurer configurer, ConnectionFactory connectionFactory,
            RpcSettings settings) {

        RabbitTemplate template = new RabbitTemplate(connectionFactory);
        configurer.configure(template, connectionFactory);
        template.setReplyAddress(settings.fixedReplyQueue());
        return template;
    }

    /** {@link Mode#TEMP_QUEUE}：关掉 Direct Reply-To，每次调用声明一个独占、自动删除的临时队列。 */
    @Bean
    RabbitTemplate tempQueueTemplate(RabbitTemplateConfigurer configurer, ConnectionFactory connectionFactory) {

        RabbitTemplate template = new RabbitTemplate(connectionFactory);
        configurer.configure(template, connectionFactory);
        template.setUseTemporaryReplyQueues(true);
        return template;
    }

    @Bean
    Queue classicReplyQueue(RpcSettings settings) {
        return QueueBuilder.durable(settings.fixedReplyQueue()).build();
    }

    @Bean
    SimpleMessageListenerContainer classicReplyListenerContainer(ConnectionFactory connectionFactory,
            RabbitTemplate fixedReplyTemplate, RpcSettings settings) {

        SimpleMessageListenerContainer container = new SimpleMessageListenerContainer(connectionFactory);
        container.setQueueNames(settings.fixedReplyQueue());
        container.setMessageListener(fixedReplyTemplate);
        container.setAcknowledgeMode(AcknowledgeMode.AUTO);
        container.setBeanName("classicReplyListenerContainer");
        return container;
    }
}
