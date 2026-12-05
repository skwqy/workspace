package com.example.kafka.rpc.client;

import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.stream.Collectors;

import org.springframework.stereotype.Component;

/**
 * 分模式延迟与结果统计，GET /api/stats 查看。
 */
@Component
public class LatencyRecorder {

    private final Map<String, List<Double>> samples = new ConcurrentHashMap<>();
    private final Map<String, long[]> counts = new ConcurrentHashMap<>(); // [ok, timeout, failed]

    public void record(String mode, double elapsedMs, String outcome) {
        this.samples.computeIfAbsent(mode, k -> new CopyOnWriteArrayList<>()).add(elapsedMs);
        long[] counters = this.counts.computeIfAbsent(mode, k -> new long[3]);
        switch (outcome) {
            case "ok" -> counters[0]++;
            case "timeout" -> counters[1]++;
            default -> counters[2]++;
        }
    }

    public Map<String, Object> snapshot() {
        return Map.of(
                "modes", this.samples.keySet().stream().sorted().collect(Collectors.toList()),
                "perMode", this.samples.entrySet().stream().sorted(Map.Entry.comparingByKey())
                        .collect(Collectors.toMap(Map.Entry::getKey, e -> summary(e.getKey()))));
    }

    private Map<String, Object> summary(String mode) {
        List<Double> list = this.samples.getOrDefault(mode, List.of()).stream().sorted().toList();
        long[] counters = this.counts.getOrDefault(mode, new long[3]);
        Map<String, Object> result = new java.util.LinkedHashMap<>();
        result.put("calls", list.size());
        result.put("ok", counters[0]);
        result.put("timeout", counters[1]);
        result.put("failed", counters[2]);
        result.put("p50Ms", percentile(list, 0.50));
        result.put("p95Ms", percentile(list, 0.95));
        result.put("p99Ms", percentile(list, 0.99));
        return result;
    }

    private static double percentile(List<Double> sorted, double p) {
        if (sorted.isEmpty()) {
            return 0;
        }
        int index = (int) Math.ceil(p * sorted.size()) - 1;
        return Math.round(sorted.get(Math.max(0, Math.min(index, sorted.size() - 1))) * 100.0) / 100.0;
    }
}
