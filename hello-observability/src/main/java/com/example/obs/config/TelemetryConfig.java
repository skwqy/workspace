package com.example.obs.config;

import io.micrometer.core.aop.CountedAspect;
import io.micrometer.core.aop.TimedAspect;
import io.micrometer.core.instrument.MeterRegistry;
import io.micrometer.observation.ObservationRegistry;
import io.micrometer.observation.aop.ObservedAspect;
import io.opentelemetry.api.OpenTelemetry;
import io.opentelemetry.api.trace.Tracer;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;

/**
 * 指标埋点与链路埋点的"接线板"。
 *
 * <p>改造为 OTel SDK 方案（spring-boot-starter-opentelemetry）后的关键差别：
 * {@code @Observed} 产出的 Observation 会经 micrometer-tracing-bridge-otel 桥接成 span，
 * 也就是说 <b>一次 {@code @Observed} 埋点同时产出 Timer（进 Prometheus）和 Span（进 Jaeger）</b>，
 * 两套埋点共享同一个上下文 —— 这是 SDK 方案相对 javaagent 方案最大的架构红利。
 *
 * <p>{@link OpenTelemetry} 实例不再由 agent 全局注入，而是 Boot 的
 * {@code OpenTelemetrySdkAutoConfiguration} 自动装配的 {@code OpenTelemetrySdk} bean：
 * 里面已经装好了 Resource（service.name 来自 spring.application.name）、采样器与 OTLP exporter。
 * 业务代码只管从这里拿 {@link Tracer} 手工埋点，不感知 SDK 初始化细节。
 */
@Configuration(proxyBeanMethods = false)
public class TelemetryConfig {

    /**
     * {@code @Observed} 的切面。<b>必须自己声明</b>：
     * Boot 只有在 {@code management.observations.annotations.enabled=true} 时才会自动装配它，
     * 而默认是关闭的 —— 只加注解不加这个 bean，注解会被静默忽略（最常见的一个坑）。
     */
    @Bean
    public ObservedAspect observedAspect(ObservationRegistry observationRegistry) {
        return new ObservedAspect(observationRegistry);
    }

    /**
     * {@code @Timed} 的切面，<b>同样必须自己声明</b>。
     *
     * <p>这里踩过一个更隐蔽的坑：Boot 的 {@code MetricsAspectsAutoConfiguration}（负责装配
     * {@link TimedAspect} 与 {@link CountedAspect}）和 {@code ObservedAspect} 共用同一个开关
     * {@code management.observations.annotations.enabled}。本工程为避免 {@code ObservedAspect}
     * 重复注册把它设成了 {@code false}，结果是 {@code @Observed} 生效、{@code @Timed}/{@code @Counted}
     * <b>全部静默失效</b> —— 编译通过、启动无警告、接口正常，只是 {@code /actuator/prometheus}
     * 里永远查不到 {@code risk_check_seconds} 这类指标。定位方式是"指标名对不上"，不是"报错"。
     *
     * <p>两个切面都显式声明后，开关保持 {@code false} 也不会再影响它们。
     */
    @Bean
    public TimedAspect timedAspect(MeterRegistry registry) {
        return new TimedAspect(registry);
    }

    @Bean
    public CountedAspect countedAspect(MeterRegistry registry) {
        return new CountedAspect(registry);
    }

    /**
     * 业务手工埋点用的 {@link Tracer}，从 Boot 自动装配的 {@code OpenTelemetrySdk} 里取。
     *
     * <p>注意：不要自己 {@code OpenTelemetrySdk.builder().build()} 再注册成 {@code OpenTelemetry} bean ——
     * Boot 已经有一个装好 exporter/采样器/Resource 的实例，再造一个是"两个 SDK"事故源
     * （与不要自己 new PrometheusMeterRegistry 是同一类错误）。
     *
     * <p>boot 自动装配的 SDK 走 micrometer-tracing-bridge-otel 的同一个 OTel Context 存储，
     * 所以这里建的 span 会自然挂到 Observation（HTTP server span / {@code @Observed}）下面，
     * 反之 {@code Span.current()} 也能读到 Observation 的当前 span。
     */
    @Bean
    public Tracer tracer(OpenTelemetry openTelemetry) {
        return openTelemetry.getTracer("com.example.obs", "0.0.1");
    }
}
