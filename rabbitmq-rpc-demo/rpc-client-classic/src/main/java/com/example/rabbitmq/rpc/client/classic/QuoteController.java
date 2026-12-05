package com.example.rabbitmq.rpc.client.classic;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.RpcNames;

import org.springframework.boot.amqp.autoconfigure.RabbitProperties;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

@RestController
@RequestMapping("/api")
public class QuoteController {

    private final ClassicQuoteClient client;
    private final LatencyRecorder recorder;
    private final RabbitProperties rabbitProperties;
    private final RpcSettings settings;

    public QuoteController(ClassicQuoteClient client, LatencyRecorder recorder,
            RabbitProperties rabbitProperties, RpcSettings settings) {

        this.client = client;
        this.recorder = recorder;
        this.rabbitProperties = rabbitProperties;
        this.settings = settings;
    }

    @PostMapping("/quote")
    public Map<String, Object> quote(@RequestBody QuoteRequest request,
            @RequestParam(defaultValue = "convert") String mode) {

        CallResult result = this.client.call(request, Mode.from(mode));
        Map<String, Object> body = new LinkedHashMap<>();
        body.put("mode", result.mode().id());
        body.put("latencyMs", result.latencyMs());
        body.put("reply", result.reply().body());
        body.put("replyTypeId", result.reply().typeId());
        return body;
    }

    @GetMapping("/stats")
    public Map<String, Object> stats() {
        return this.recorder.snapshot();
    }

    @GetMapping("/info")
    public Map<String, Object> info() {
        Map<String, Object> body = new LinkedHashMap<>();
        body.put("replyTimeoutMs", this.rabbitProperties.getTemplate().getReplyTimeout().toMillis());
        body.put("requestQueue", RpcNames.REQUEST_QUEUE);
        body.put("directReplyTo", RpcNames.DIRECT_REPLY_TO);
        body.put("fixedReplyQueue", this.settings.fixedReplyQueue());
        body.put("trustedPackage", this.settings.trustedPackage());
        body.put("modes", List.of("convert", "message", "fixed", "temp_queue"));
        return body;
    }
}
