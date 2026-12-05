package com.example.kafka.rpc.server;

import org.apache.kafka.clients.admin.NewTopic;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.kafka.config.TopicBuilder;

import com.example.kafka.rpc.contract.RpcTopics;

/**
 * Topic 声明：依赖 Boot 自动装配的 KafkaAdmin 在启动时向 broker 申报。
 * 分区数 = 3，与监听并发一致；回复 Topic 供三种模式的回复消费共用。
 */
@Configuration
public class KafkaServerConfig {

    @Bean
    NewTopic requestTopic() {
        return TopicBuilder.name(RpcTopics.REQUEST_TOPIC).partitions(3).replicas(1).build();
    }

    @Bean
    NewTopic replyTopic() {
        return TopicBuilder.name(RpcTopics.REPLY_TOPIC).partitions(3).replicas(1).build();
    }
}
