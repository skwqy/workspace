package com.example.rabbitmq.rpc.server;

import java.math.BigDecimal;
import java.math.RoundingMode;

import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.QuoteResponse;
import com.example.rabbitmq.rpc.contract.RpcNames;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

import org.springframework.amqp.core.Message;
import org.springframework.amqp.rabbit.annotation.RabbitListener;
import org.springframework.stereotype.Component;

/**
 * 被调方：收到请求 → 计算 → 返回结果。
 *
 * <p>关键在于「返回结果」这一步不需要任何代码：方法有返回值时，
 * {@code MessagingMessageListenerAdapter} 会把返回值转成消息，发送到请求消息
 * {@code reply_to} 属性指定的地址，并把 {@code correlationId} 原样复制过去
 * （见 spring-rabbit 的 AbstractAdaptableMessageListener#postProcessResponse）。
 */
@Component
public class QuoteRequestListener {

    private static final Logger log = LoggerFactory.getLogger(QuoteRequestListener.class);

    private static final String NODE_ID = "server-" + ProcessHandle.current().pid();

    private final ServerStats stats;

    public QuoteRequestListener(ServerStats stats) {
        this.stats = stats;
    }

    @RabbitListener(queues = RpcNames.REQUEST_QUEUE, concurrency = "2-8")
    public QuoteResponse onRequest(QuoteRequest request, Message message) throws InterruptedException {
        long start = System.nanoTime();
        var props = message.getMessageProperties();

        // 这行日志是整条链路的证据：replyTo 已被 broker 从 "amq.rabbitmq.reply-to"
        // 改写成 "amq.rabbitmq.reply-to.<guid>"，correlationId 则是调用方生成的 UUID。
        log.info("收到请求 sku={} qty={} delayMs={} replyTo={} correlationId={} deliveryTag={} redelivered={}",
                request.sku(), request.quantity(), request.delayMillis(),
                props.getReplyTo(), props.getCorrelationId(), props.getDeliveryTag(), props.isRedelivered());

        try {
            if (request.sku() == null || request.sku().isBlank()) {
                throw new IllegalArgumentException("sku 不能为空");
            }
            if (request.quantity() <= 0) {
                throw new IllegalArgumentException("quantity 必须大于 0");
            }
            if ("FAIL".equalsIgnoreCase(request.sku())) {
                throw new IllegalStateException("模拟业务异常：sku=FAIL");
            }
            if (request.delayMillis() > 0) {
                Thread.sleep(request.delayMillis());
            }

            BigDecimal unitPrice = BigDecimal
                    .valueOf(100L + Math.floorMod(request.sku().hashCode(), 900))
                    .setScale(2, RoundingMode.HALF_UP);
            BigDecimal total = unitPrice.multiply(BigDecimal.valueOf(request.quantity()));
            long serviceMs = (System.nanoTime() - start) / 1_000_000L;

            stats.recordSuccess(serviceMs);
            log.info("处理完成 sku={} 耗时={}ms 返回给 replyTo={}", request.sku(), serviceMs, props.getReplyTo());
            return new QuoteResponse(request.sku(), request.quantity(), unitPrice, total,
                    NODE_ID + "/" + Thread.currentThread().getName(), serviceMs);
        }
        catch (RuntimeException | InterruptedException ex) {
            stats.recordFailure();
            // 抛出后容器按 default-requeue-rejected=false 拒绝消息（进死信），
            // 并且【不会】给调用方任何回复 —— 调用方只能等到超时。
            log.warn("处理失败 sku={} 原因={}，本消息将不会被回复", request.sku(), ex.toString());
            throw ex;
        }
    }
}
