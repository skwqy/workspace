package com.example.rabbitmq.rpc.server;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.atomic.AtomicLong;

import org.springframework.stereotype.Component;

/** 被调方计数器：证明请求确实被处理了、处理了多久、失败了几条。 */
@Component
public class ServerStats {

    private final AtomicLong handled = new AtomicLong();
    private final AtomicLong failed = new AtomicLong();
    private final AtomicLong totalServiceMs = new AtomicLong();
    private final AtomicLong maxServiceMs = new AtomicLong();

    void recordSuccess(long serviceMs) {
        handled.incrementAndGet();
        totalServiceMs.addAndGet(serviceMs);
        maxServiceMs.accumulateAndGet(serviceMs, Math::max);
    }

    void recordFailure() {
        failed.incrementAndGet();
    }

    public Map<String, Object> snapshot() {
        long ok = handled.get();
        Map<String, Object> map = new LinkedHashMap<>();
        map.put("handled", ok);
        map.put("failed", failed.get());
        map.put("avgServiceMs", ok == 0 ? 0 : totalServiceMs.get() / ok);
        map.put("maxServiceMs", maxServiceMs.get());
        map.put("node", "server-" + ProcessHandle.current().pid());
        return map;
    }
}
