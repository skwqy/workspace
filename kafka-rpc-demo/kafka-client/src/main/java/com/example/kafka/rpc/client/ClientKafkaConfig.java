package com.example.kafka.rpc.client;

import java.util.HashMap;
import java.util.Map;

import org.apache.kafka.clients.consumer.ConsumerConfig;
import org.apache.kafka.clients.producer.ProducerConfig;
import org.apache.kafka.common.serialization.StringDeserializer;
import org.apache.kafka.common.serialization.StringSerializer;
import org.springframework.boot.kafka.autoconfigure.KafkaProperties;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.kafka.core.DefaultKafkaConsumerFactory;
import org.springframework.kafka.core.DefaultKafkaProducerFactory;
import org.springframework.kafka.core.KafkaTemplate;
import org.springframework.kafka.listener.ConcurrentMessageListenerContainer;
import org.springframework.kafka.listener.ContainerProperties;
import org.springframework.kafka.requestreply.ReplyingKafkaTemplate;
import org.springframework.kafka.support.serializer.JacksonJsonDeserializer;
import org.springframework.kafka.support.serializer.JacksonJsonSerializer;

import com.example.kafka.rpc.contract.QuoteRequest;
import com.example.kafka.rpc.contract.QuoteResponse;
import com.example.kafka.rpc.contract.RpcTopics;

/**
 * 客户端装配。要点：
 * <ul>
 * <li>回复值统一按本地类型 {@link QuoteResponse} 反序列化（{@code useHeadersIfPresent=false}），
 * 与服务端写的类型头无关——对应 RabbitMQ 版「message 模式」的思路，不受信任包限制；</li>
 * <li>{@code replyingKafkaTemplate} 与 {@code sharedReplyListener} 各有一个回复消费者，
 * 属于不同消费组 → 各自收到<b>每一条</b>回复，靠 correlationId 筛出属于自己的（这是
 * Kafka 共享回复 Topic 的固有代价，见 README）；</li>
 * <li>{@code setSharedReplyTopic(true)} 告诉模板「无主回复是常态」，避免刷警告。</li>
 * </ul>
 */
@Configuration
public class ClientKafkaConfig {

    private static String bootstrap(KafkaProperties kafkaProperties) {
        var servers = kafkaProperties.getBootstrapServers();
        return servers == null || servers.isEmpty() ? "127.0.0.1:9092" : servers.getFirst();
    }

    @Bean
    DefaultKafkaProducerFactory<String, QuoteRequest> rpcProducerFactory(KafkaProperties kafkaProperties) {
        Map<String, Object> conf = new HashMap<>();
        conf.put(ProducerConfig.BOOTSTRAP_SERVERS_CONFIG, bootstrap(kafkaProperties));
        conf.put(ProducerConfig.ACKS_CONFIG, "all");
        conf.put(ProducerConfig.LINGER_MS_CONFIG, 0);
        // 无参构造：按运行时类型写类型头，服务端按头反序列化
        return new DefaultKafkaProducerFactory<>(conf, new StringSerializer(), new JacksonJsonSerializer<>());
    }

    @Bean
    KafkaTemplate<String, QuoteRequest> rpcRequestTemplate(
            DefaultKafkaProducerFactory<String, QuoteRequest> rpcProducerFactory) {
        return new KafkaTemplate<>(rpcProducerFactory);
    }

    @Bean
    DefaultKafkaConsumerFactory<String, QuoteResponse> replyConsumerFactory(KafkaProperties kafkaProperties) {
        Map<String, Object> conf = new HashMap<>();
        conf.put(ConsumerConfig.BOOTSTRAP_SERVERS_CONFIG, bootstrap(kafkaProperties));
        conf.put(ConsumerConfig.ENABLE_AUTO_COMMIT_CONFIG, false);
        conf.put(ConsumerConfig.AUTO_OFFSET_RESET_CONFIG, "latest");
        // useHeadersIfPresent=false：回复类型在本地写死，与服务端写的类型头无关
        return new DefaultKafkaConsumerFactory<>(conf, new StringDeserializer(),
                new JacksonJsonDeserializer<>(QuoteResponse.class, false));
    }

    /** replying 模板专用的回复容器（模板构造器收的是容器实例，不是工厂）。 */
    @Bean
    ConcurrentMessageListenerContainer<String, QuoteResponse> replyingReplyContainer(
            DefaultKafkaConsumerFactory<String, QuoteResponse> replyConsumerFactory) {
        ContainerProperties containerProps = new ContainerProperties(RpcTopics.REPLY_TOPIC);
        containerProps.setClientId("rpc-reply-replying");
        containerProps.setGroupId("rpc-quote-reply-replying");
        ConcurrentMessageListenerContainer<String, QuoteResponse> container =
                new ConcurrentMessageListenerContainer<>(replyConsumerFactory, containerProps);
        container.setConcurrency(1);
        return container;
    }

    @Bean
    ReplyingKafkaTemplate<String, QuoteRequest, QuoteResponse> replyingKafkaTemplate(
            DefaultKafkaProducerFactory<String, QuoteRequest> rpcProducerFactory,
            ConcurrentMessageListenerContainer<String, QuoteResponse> replyingReplyContainer,
            RpcClientProperties properties) {

        ReplyingKafkaTemplate<String, QuoteRequest, QuoteResponse> template =
                new ReplyingKafkaTemplate<>(rpcProducerFactory, replyingReplyContainer);
        // correlationId 用可读的 UUID 字符串（默认 true 是 16 字节二进制），日志与手工匹配更直观
        template.setBinaryCorrelation(false);
        // 回复 Topic 与 shared/raw 模式共用，模板收到无主回复是常态，降级为 debug 日志
        template.setSharedReplyTopic(true);
        template.setDefaultReplyTimeout(properties.getReplyTimeout());
        return template;
    }

    /** shared 模式回复监听容器的工厂，@KafkaListener(containerFactory="sharedReplyContainerFactory") 引用。 */
    @Bean
    org.springframework.kafka.config.ConcurrentKafkaListenerContainerFactory<String, QuoteResponse> sharedReplyContainerFactory(
            DefaultKafkaConsumerFactory<String, QuoteResponse> replyConsumerFactory) {
        var factory = new org.springframework.kafka.config.ConcurrentKafkaListenerContainerFactory<String, QuoteResponse>();
        factory.setConsumerFactory(replyConsumerFactory);
        return factory;
    }
}
