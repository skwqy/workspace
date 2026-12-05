package com.example.kafka.rpc.server;

import java.util.Map;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class ServerStatusController {

    private final ServerStats stats;

    public ServerStatusController(ServerStats stats) {
        this.stats = stats;
    }

    @GetMapping("/server/stats")
    public Map<String, Object> stats() {
        return Map.of(
                "processed", this.stats.count(),
                "avgServerMs", Math.round(this.stats.avgMs() * 100.0) / 100.0,
                "maxServerMs", this.stats.maxMs());
    }
}
