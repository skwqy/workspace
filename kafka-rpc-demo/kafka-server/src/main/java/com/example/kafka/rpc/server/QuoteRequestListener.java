package com.example.kafka.rpc.server;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.kafka.annotation.KafkaListener;
import org.springframework.kafka.support.KafkaHeaders;
import org.springframework.kafka.support.KafkaUtils;
import org.springframework.stereotype.Component;

import java.nio.charset.StandardCharsets;
import java.time.Instant;
import java.util.concurrent.atomic.AtomicLong;

import org.apache.kafka.clients.consumer.ConsumerRecord;
import org.apache.kafka.clients.producer.ProducerRecord;
import org.apache.kafka.common.header.Header;

import com.example.kafka.rpc.contract.QuoteRequest;
import com.example.kafka.rpc.contract.QuoteResponse;
import com.example.kafka.rpc.contract.RpcTopics;

/**
 * 被调方监听器：对三种调用模式完全无感知。
 * <p>
 * 无论回复是谁要的，协议只有一条：请求记录带上 {@code kafka_replyTopic} 与
 * {@code kafka_correlationId} 两个头，本方法把这两个头原样带回回复记录。
 * ReplyingKafkaTemplate、手写监听器、裸客户端都遵循同一协议。
 */
@Component
public class QuoteRequestListener {

    private static final Logger log = LoggerFactory.getLogger(QuoteRequestListener.class);

    private static final long BASE_SERVICE_MS = 5;

    private final org.springframework.kafka.core.KafkaTemplate<String, QuoteResponse> template;
    private final ServerStats stats;

    public QuoteRequestListener(org.springframework.kafka.core.KafkaTemplate<String, QuoteResponse> template,
            ServerStats stats) {
        this.template = template;
        this.stats = stats;
    }

    @KafkaListener(id = "quote-server", topics = RpcTopics.REQUEST_TOPIC, concurrency = "3")
    public void onMessage(ConsumerRecord<String, QuoteRequest> record) {
        long start = System.nanoTime();
        byte[] replyTopic = header(record, RpcTopics.HDR_REPLY_TOPIC);
        byte[] correlationId = header(record, RpcTopics.HDR_CORRELATION_ID);
        QuoteRequest request = record.value();

        if (replyTopic == null) {
            log.warn("请求缺少 {} 头，无法回复，丢弃: {}", RpcTopics.HDR_REPLY_TOPIC,
                    KafkaUtils.format(record));
            return;
        }

        log.info("收到请求 sku={} qty={} delayMs={} partition={} offset={} replyTo={} correlationId={}",
                request.sku(), request.quantity(), request.delayMs(),
                record.partition(), record.offset(),
                new String(replyTopic, StandardCharsets.UTF_8),
                correlationId == null ? "null" : new String(correlationId, StandardCharsets.UTF_8));

        // 模拟业务耗时；sku=FAIL 抛异常，容器按默认错误处理器重试后跳过，本条请求永远没有回复
        if (request.delayMs() != null && request.delayMs() > 0) {
            try {
                Thread.sleep(request.delayMs());
            }
            catch (InterruptedException ex) {
                Thread.currentThread().interrupt();
                return;
            }
        }
        if ("FAIL".equals(request.sku())) {
            throw new IllegalStateException("模拟业务失败: sku=" + request.sku());
        }

        long sequence = this.stats.nextSequence();
        long serverMs = (long) ((System.nanoTime() - start) / 1_000_000.0) + BASE_SERVICE_MS;
        QuoteResponse reply = new QuoteResponse(request.sku(),
                new java.math.BigDecimal("19.90"),
                new java.math.BigDecimal("19.90").multiply(java.math.BigDecimal.valueOf(request.quantity())),
                Instant.now(), serverMs, sequence);

        ProducerRecord<String, QuoteResponse> replyRecord =
                new ProducerRecord<>(new String(replyTopic, StandardCharsets.UTF_8), record.key(), reply);
        if (correlationId != null) {
            replyRecord.headers().add(KafkaHeaders.CORRELATION_ID, correlationId);
        }
        byte[] replyPartition = header(record, KafkaHeaders.REPLY_PARTITION);
        if (replyPartition != null) {
            replyRecord.headers().add(KafkaHeaders.REPLY_PARTITION, replyPartition);
        }

        this.stats.record(serverMs);
        log.info("回复完成 sequence={} serverMs={} replyTo={} correlationId={}",
                sequence, serverMs,
                replyRecord.topic(), correlationId == null ? "null" : new String(correlationId, StandardCharsets.UTF_8));
        this.template.send(replyRecord);
    }

    private static byte[] header(ConsumerRecord<String, QuoteRequest> record, String key) {
        Header header = record.headers().lastHeader(key);
        return header == null ? null : header.value();
    }
}
