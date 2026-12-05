package com.example.kafka.rpc.client;

import java.util.List;
import java.util.Map;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

import com.example.kafka.rpc.contract.QuoteRequest;

/**
 * REST 入口：POST /api/quote?mode=replying|shared|raw。模式切换按请求进行，无需重启。
 * 请求体即被调方约定的语义：sku=FAIL 触发服务端异常；delayMs=2000 触发客户端超时。
 */
@RestController
@RequestMapping("/api")
public class QuoteController {

    private final QuoteRpcService service;
    private final RpcClientProperties properties;
    private final SharedReplyRegistry registry;
    private final LatencyRecorder recorder;

    public QuoteController(QuoteRpcService service, RpcClientProperties properties,
            SharedReplyRegistry registry, LatencyRecorder recorder) {
        this.service = service;
        this.properties = properties;
        this.registry = registry;
        this.recorder = recorder;
    }

    @PostMapping("/quote")
    public CallResult quote(@RequestBody QuoteRequest request,
            @RequestParam(defaultValue = "replying") String mode) {
        return this.service.call(request, Mode.from(mode));
    }

    @GetMapping("/info")
    public Map<String, Object> info() {
        return Map.of(
                "app", "kafka-rpc-demo client",
                "modes", List.of("replying", "shared", "raw"),
                "defaultMode", "replying",
                "replyTimeoutMs", this.properties.getReplyTimeout().toMillis());
    }

    @GetMapping("/stats")
    public Map<String, Object> stats() {
        return Map.of(
                "latency", this.recorder.snapshot(),
                "sharedInFlight", this.registry.inFlight());
    }
}
