package com.example.rabbitmq.rpc.client;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.RpcNames;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

@RestController
@RequestMapping("/api")
public class QuoteController {

    private final QuoteRpcService rpcService;
    private final LatencyRecorder recorder;
    private final RpcClientProperties properties;

    public QuoteController(QuoteRpcService rpcService, LatencyRecorder recorder,
            RpcClientProperties properties) {

        this.rpcService = rpcService;
        this.recorder = recorder;
        this.properties = properties;
    }

    @PostMapping("/quote")
    public Map<String, Object> quote(@RequestBody QuoteRequest request,
            @RequestParam(defaultValue = "direct") String mode) {

        CallResult result = this.rpcService.call(request, Mode.from(mode));
        Map<String, Object> body = new LinkedHashMap<>();
        body.put("mode", result.mode().id());
        body.put("latencyMs", result.latencyMs());
        body.put("reply", result.reply());
        return body;
    }

    @GetMapping("/stats")
    public Map<String, Object> stats() {
        return this.recorder.snapshot();
    }

    @GetMapping("/info")
    public Map<String, Object> info() {
        Map<String, Object> body = new LinkedHashMap<>();
        body.put("replyTimeoutMs", this.properties.replyTimeout().toMillis());
        body.put("requestQueue", RpcNames.REQUEST_QUEUE);
        body.put("directReplyTo", RpcNames.DIRECT_REPLY_TO);
        body.put("fixedReplyQueue", this.properties.fixedReplyQueue());
        body.put("modes", List.of("direct", "temp", "fixed", "raw"));
        return body;
    }
}
