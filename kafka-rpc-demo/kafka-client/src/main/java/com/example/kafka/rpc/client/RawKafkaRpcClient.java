package com.example.kafka.rpc.client;

import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.UUID;

import org.apache.kafka.clients.consumer.ConsumerConfig;
import org.apache.kafka.clients.consumer.ConsumerRecord;
import org.apache.kafka.clients.consumer.ConsumerRecords;
import org.apache.kafka.clients.consumer.KafkaConsumer;
import org.apache.kafka.clients.producer.KafkaProducer;
import org.apache.kafka.clients.producer.ProducerConfig;
import org.apache.kafka.clients.producer.ProducerRecord;
import org.apache.kafka.common.PartitionInfo;
import org.apache.kafka.common.TopicPartition;
import org.apache.kafka.common.header.Header;
import org.apache.kafka.common.serialization.ByteArrayDeserializer;
import org.apache.kafka.common.serialization.ByteArraySerializer;
import org.apache.kafka.common.serialization.StringDeserializer;
import org.apache.kafka.common.serialization.StringSerializer;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.stereotype.Component;

import tools.jackson.databind.json.JsonMapper;

import com.example.kafka.rpc.contract.QuoteRequest;
import com.example.kafka.rpc.contract.QuoteResponse;
import com.example.kafka.rpc.contract.RpcTopics;

/**
 * raw 模式：完全绕开 Spring Kafka，用原生 {@link KafkaProducer}/{@link KafkaConsumer}
 * 手写整条 Request-Reply 链路，证明机制本身。
 * <ul>
 * <li>不用序列化器框架：手工 {@code JsonMapper} 写 / 读字节数组；</li>
 * <li>回复消费用 {@code assign() + endOffsets() + seek()}：跳过消费组与再均衡，直接站到分区末尾等新记录——
 * 相当于 RabbitMQ 版 raw 模式的"每次现订阅"，但没有 broker 配合，只能用消费位置模拟；</li>
 * <li><b>必须先定位到末尾再发送</b>：否则回复先于消费位置就绪，会被当成旧数据跳过，调用只能超时。
 * {@code seekToEnd} 是懒生效的（要等下次 poll），所以用 {@code endOffsets + seek} 同步定位；</li>
 * <li>producer/consumer 都不是线程安全的：整条调用 {@code synchronized}，吞吐换正确性。</li>
 * </ul>
 */
@Component
public class RawKafkaRpcClient implements AutoCloseable {

    private static final org.slf4j.Logger log = org.slf4j.LoggerFactory.getLogger(RawKafkaRpcClient.class);

    private final String bootstrapServers;
    private final JsonMapper mapper = JsonMapper.builder().build();
    private final KafkaProducer<String, byte[]> producer;
    private final KafkaConsumer<String, byte[]> consumer;
    private final String groupId = "rpc-quote-raw-" + UUID.randomUUID();

    private volatile List<TopicPartition> replyPartitions;

    public RawKafkaRpcClient(@Value("${spring.kafka.bootstrap-servers:127.0.0.1:9092}") String bootstrapServers) {
        this.bootstrapServers = bootstrapServers;
        Map<String, Object> producerConf = Map.of(
                ProducerConfig.BOOTSTRAP_SERVERS_CONFIG, bootstrapServers,
                ProducerConfig.ACKS_CONFIG, "all",
                ProducerConfig.KEY_SERIALIZER_CLASS_CONFIG, StringSerializer.class.getName(),
                ProducerConfig.VALUE_SERIALIZER_CLASS_CONFIG, ByteArraySerializer.class.getName());
        this.producer = new KafkaProducer<>(producerConf);

        Map<String, Object> consumerConf = new java.util.HashMap<>();
        consumerConf.put(ConsumerConfig.BOOTSTRAP_SERVERS_CONFIG, bootstrapServers);
        consumerConf.put(ConsumerConfig.GROUP_ID_CONFIG, this.groupId);
        consumerConf.put(ConsumerConfig.ENABLE_AUTO_COMMIT_CONFIG, false);
        consumerConf.put(ConsumerConfig.AUTO_OFFSET_RESET_CONFIG, "latest");
        consumerConf.put(ConsumerConfig.KEY_DESERIALIZER_CLASS_CONFIG, StringDeserializer.class.getName());
        consumerConf.put(ConsumerConfig.VALUE_DESERIALIZER_CLASS_CONFIG, ByteArrayDeserializer.class.getName());
        // RPC 等回复要的是"一到就醒"：fetch.max.wait.ms 调小 + min.bytes=1，
        // 避免 broker 把空 fetch 拉满 500ms 才让消费者回头
        consumerConf.put(ConsumerConfig.FETCH_MAX_WAIT_MS_CONFIG, 50);
        consumerConf.put(ConsumerConfig.FETCH_MIN_BYTES_CONFIG, 1);
        this.consumer = new KafkaConsumer<>(consumerConf);
    }

    public synchronized QuoteResponse call(QuoteRequest request, Duration timeout) {
        ensureReplyPartitions();
        // 先把消费位置推到末尾，再发请求：保证"发出的回复"一定在消费位置之后。
        // 注意 seekToEnd 是懒生效的（要等下一次 poll 才能确定位置），这里用 endOffsets + seek
        // 显式拿末尾 offset，一次网络调用、同步生效、无歧义。
        var endOffsets = this.consumer.endOffsets(this.replyPartitions);
        this.replyPartitions.forEach(partition -> this.consumer.seek(partition, endOffsets.get(partition)));

        String correlationId = UUID.randomUUID().toString();
        byte[] payload = this.mapper.writeValueAsBytes(request);
        ProducerRecord<String, byte[]> record =
                new ProducerRecord<>(RpcTopics.REQUEST_TOPIC, request.sku(), payload);
        record.headers().add(RpcTopics.HDR_REPLY_TOPIC, RpcTopics.REPLY_TOPIC.getBytes(StandardCharsets.UTF_8));
        record.headers().add(RpcTopics.HDR_CORRELATION_ID, correlationId.getBytes(StandardCharsets.UTF_8));
        try {
            this.producer.send(record).get(timeout.toMillis(), java.util.concurrent.TimeUnit.MILLISECONDS);
        }
        catch (Exception ex) {
            throw new RpcFailedException("请求发送失败", ex);
        }

        long deadline = System.nanoTime() + timeout.toNanos();
        int polls = 0;
        while (System.nanoTime() < deadline) {
            ConsumerRecords<String, byte[]> records = this.consumer.poll(Duration.ofMillis(50));
            polls++;
            for (ConsumerRecord<String, byte[]> candidate : records) {
                Header correlation = candidate.headers().lastHeader(RpcTopics.HDR_CORRELATION_ID);
                if (correlation == null
                        || !correlationId.equals(new String(correlation.value(), StandardCharsets.UTF_8))) {
                    continue; // 别人的回复，跳过
                }
                log.info("raw 命中: polls={} 总耗时约 {} ms", polls,
                        (System.nanoTime() - deadline + timeout.toNanos()) / 1_000_000);
                return this.mapper.readValue(candidate.value(), QuoteResponse.class);
            }
        }
        log.warn("raw 超时: polls={} correlationId={}", polls, correlationId);
        throw new RpcTimeoutException("等回复超时（" + timeout.toMillis() + " ms），correlationId=" + correlationId);
    }

    private void ensureReplyPartitions() {
        if (this.replyPartitions == null) {
            List<PartitionInfo> infos = this.consumer.partitionsFor(RpcTopics.REPLY_TOPIC);
            this.replyPartitions = infos.stream()
                    .map(info -> new TopicPartition(info.topic(), info.partition()))
                    .toList();
            this.consumer.assign(this.replyPartitions);
        }
    }

    @Override
    public synchronized void close() {
        this.producer.close();
        this.consumer.close();
    }
}
