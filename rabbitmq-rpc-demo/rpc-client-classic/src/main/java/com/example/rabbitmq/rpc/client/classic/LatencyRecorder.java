package com.example.rabbitmq.rpc.client.classic;

import java.util.Arrays;
import java.util.Deque;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentLinkedDeque;
import java.util.concurrent.atomic.AtomicLong;

import org.springframework.stereotype.Component;

/**
 * 按模式记录端到端耗时（调用方视角，含等待队列、网络、服务端处理）。
 *
 * <p>只保留最近 {@value #CAPACITY} 个样本，够做现场对比，不是生产级指标系统。
 */
@Component
public class LatencyRecorder {

    private static final int CAPACITY = 2000;

    private final Map<String, Deque<Long>> samples = new ConcurrentHashMap<>();
    private final Map<String, AtomicLong> ok = new ConcurrentHashMap<>();
    private final Map<String, AtomicLong> timeout = new ConcurrentHashMap<>();
    private final Map<String, AtomicLong> error = new ConcurrentHashMap<>();

    public void record(String mode, long micros, String outcome) {
        Deque<Long> deque = this.samples.computeIfAbsent(mode, key -> new ConcurrentLinkedDeque<>());
        deque.addLast(micros);
        while (deque.size() > CAPACITY) {
            deque.pollFirst();
        }
        switch (outcome) {
            case "ok" -> this.ok.computeIfAbsent(mode, key -> new AtomicLong()).incrementAndGet();
            case "timeout" -> this.timeout.computeIfAbsent(mode, key -> new AtomicLong()).incrementAndGet();
            default -> this.error.computeIfAbsent(mode, key -> new AtomicLong()).incrementAndGet();
        }
    }

    public Map<String, Object> snapshot() {
        Map<String, Object> result = new LinkedHashMap<>();
        this.samples.forEach((mode, deque) -> {
            long[] values = deque.stream().mapToLong(Long::longValue).toArray();
            Arrays.sort(values);
            Map<String, Object> item = new LinkedHashMap<>();
            item.put("samples", values.length);
            item.put("ok", this.ok.getOrDefault(mode, new AtomicLong()).get());
            item.put("timeout", this.timeout.getOrDefault(mode, new AtomicLong()).get());
            item.put("error", this.error.getOrDefault(mode, new AtomicLong()).get());
            item.put("p50Ms", percentile(values, 50));
            item.put("p95Ms", percentile(values, 95));
            item.put("p99Ms", percentile(values, 99));
            item.put("maxMs", values.length == 0 ? 0.0 : round(values[values.length - 1] / 1000.0));
            result.put(mode, item);
        });
        return result;
    }

    private static double percentile(long[] sorted, int p) {
        if (sorted.length == 0) {
            return 0.0;
        }
        int index = (int) Math.ceil(p / 100.0 * sorted.length) - 1;
        index = Math.max(0, Math.min(sorted.length - 1, index));
        return round(sorted[index] / 1000.0);
    }

    private static double round(double value) {
        return Math.round(value * 1000.0) / 1000.0;
    }
}
