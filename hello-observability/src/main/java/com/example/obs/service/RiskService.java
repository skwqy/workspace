package com.example.obs.service;

import io.micrometer.core.annotation.Timed;
import io.opentelemetry.api.common.AttributeKey;
import io.opentelemetry.api.trace.Span;
import io.opentelemetry.api.trace.Tracer;
import io.opentelemetry.context.Scope;
import java.util.concurrent.ThreadLocalRandom;
import org.springframework.stereotype.Service;

/**
 * 风控服务：演示"手工 span + {@code @Timed} 打在同一方法上"的共存形态。
 *
 * <p>两个埋点由两套彼此独立的机制消费：
 * <ul>
 *   <li>手工 {@code tracer.spanBuilder(...)} —— 直接走 OTel SDK，产出 Span（进 Jaeger）；</li>
 *   <li>{@code @Timed} —— 由 Micrometer 的 TimedAspect 织入，产出 Timer（进 Prometheus）。</li>
 * </ul>
 *
 * <p>SDK 方案迁移说明：原 javaagent 方案里这里用的是 {@code @WithSpan} 注解，
 * 但该注解只被 agent 的字节码插桩消费，纯 SDK 路径不织入（静默失效），所以改为手工 span。
 * 方法参数上的 {@code @SpanAttribute} 同理，改为 {@code setAttribute(...)} 显式挂属性。
 */
@Service
public class RiskService {

    private static final AttributeKey<String> SKU = AttributeKey.stringKey("order.sku");
    private static final AttributeKey<Long> QTY = AttributeKey.longKey("order.qty");

    private final Tracer tracer;

    public RiskService(Tracer tracer) {
        this.tracer = tracer;
    }

    public Decision check(String sku, int qty) {
        Span span = tracer.spanBuilder("risk.check")
                .setAttribute(SKU, sku)
                .setAttribute(QTY, qty)
                .startSpan();
        try (Scope ignored = span.makeCurrent()) {
            sleep(ThreadLocalRandom.current().nextInt(20, 60));
            // 单笔超过 50 件走人工审核：返回拒绝，业务层据此抛异常，上游 span 会记录 ERROR
            if (qty > 50) {
                return new Decision(false, "qty over single-order limit");
            }
            return new Decision(true, "ok");
        } finally {
            span.end();
        }
    }

    public record Decision(boolean approved, String remark) {
    }

    private static void sleep(long ms) {
        try {
            Thread.sleep(ms);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }
}
