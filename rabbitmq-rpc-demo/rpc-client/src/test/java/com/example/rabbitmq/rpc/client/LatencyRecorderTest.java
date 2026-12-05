package com.example.rabbitmq.rpc.client;

import org.junit.jupiter.api.Test;

import java.util.Map;

import static org.assertj.core.api.Assertions.assertThat;

class LatencyRecorderTest {

    @Test
    void percentilesAreComputedOnSortedSamples() {
        LatencyRecorder recorder = new LatencyRecorder();
        // 1..100 毫秒，各一条
        for (int i = 1; i <= 100; i++) {
            recorder.record("direct", i * 1000L, "ok");
        }

        Map<String, Object> snapshot = recorder.snapshot();
        @SuppressWarnings("unchecked")
        Map<String, Object> direct = (Map<String, Object>) snapshot.get("direct");

        assertThat(direct.get("samples")).isEqualTo(100);
        assertThat(direct.get("ok")).isEqualTo(100L);
        assertThat(direct.get("p50Ms")).isEqualTo(50.0);
        assertThat(direct.get("p95Ms")).isEqualTo(95.0);
        assertThat(direct.get("p99Ms")).isEqualTo(99.0);
        assertThat(direct.get("maxMs")).isEqualTo(100.0);
    }

    @Test
    void outcomesAreCountedSeparately() {
        LatencyRecorder recorder = new LatencyRecorder();
        recorder.record("temp", 1000, "ok");
        recorder.record("temp", 2000, "timeout");
        recorder.record("temp", 3000, "error");

        @SuppressWarnings("unchecked")
        Map<String, Object> temp = (Map<String, Object>) recorder.snapshot().get("temp");
        assertThat(temp.get("ok")).isEqualTo(1L);
        assertThat(temp.get("timeout")).isEqualTo(1L);
        assertThat(temp.get("error")).isEqualTo(1L);
    }
}
