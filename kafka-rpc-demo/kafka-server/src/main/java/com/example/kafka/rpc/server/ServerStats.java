package com.example.kafka.rpc.server;

import java.util.concurrent.atomic.AtomicLong;

import org.springframework.stereotype.Component;

/**
 * 被调方处理统计：给「客户端 504 但服务端其实处理完了」的实验提供证据。
 */
@Component
public class ServerStats {

    private final AtomicLong count = new AtomicLong();
    private final AtomicLong totalMs = new AtomicLong();
    private final AtomicLong maxMs = new AtomicLong();

    public long nextSequence() {
        return this.count.incrementAndGet();
    }

    public void record(long serverMs) {
        this.totalMs.addAndGet(serverMs);
        this.maxMs.accumulateAndGet(serverMs, Math::max);
    }

    public long count() {
        return this.count.get();
    }

    public double avgMs() {
        long c = this.count.get();
        return c == 0 ? 0 : (double) this.totalMs.get() / c;
    }

    public long maxMs() {
        return this.maxMs.get();
    }
}
