package com.example.kafka.rpc.client;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.kafka.annotation.KafkaListener;
import org.springframework.stereotype.Component;

import java.nio.charset.StandardCharsets;

import org.apache.kafka.clients.consumer.ConsumerRecord;
import org.apache.kafka.common.header.Header;

import com.example.kafka.rpc.contract.QuoteResponse;
import com.example.kafka.rpc.contract.RpcTopics;

/**
 * shared 模式的回复监听器：常驻消费 {@code rpc.quote.reply}，按 correlationId 对号入座。
 * <p>
 * 注意它和 replying 模板的内置容器属于<b>不同消费组</b>——每条回复两个组都会收到，
 * 不属于自己的 correlationId 在这里被静默丢弃（日志 debug 级）。这就是 Kafka 没有
 * broker 侧"回复私用通道"的代价：广播由客户端自己消化。
 */
@Component
public class SharedReplyListener {

    private static final Logger log = LoggerFactory.getLogger(SharedReplyListener.class);

    private final SharedReplyRegistry registry;

    public SharedReplyListener(SharedReplyRegistry registry) {
        this.registry = registry;
    }

    @KafkaListener(id = "shared-reply", topics = RpcTopics.REPLY_TOPIC,
            containerFactory = "sharedReplyContainerFactory", groupId = "rpc-quote-reply-shared")
    public void onReply(ConsumerRecord<String, QuoteResponse> record) {
        Header correlation = record.headers().lastHeader(RpcTopics.HDR_CORRELATION_ID);
        if (correlation == null) {
            log.debug("回复缺少 correlationId 头，丢弃: partition={} offset={}", record.partition(), record.offset());
            return;
        }
        String correlationId = new String(correlation.value(), StandardCharsets.UTF_8);
        boolean completed = this.registry.complete(correlationId, record.value());
        if (completed) {
            log.info("唤醒等待者 correlationId={} partition={} offset={}",
                    correlationId, record.partition(), record.offset());
        }
        else {
            log.info("迟到/无主回复 correlationId={} — 没有线程在等它（等待者已超时离开）", correlationId);
        }
    }
}
