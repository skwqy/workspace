package com.example.kafka.rpc.client;

import java.time.Duration;

import org.springframework.boot.context.properties.ConfigurationProperties;

@ConfigurationProperties(prefix = "demo.rpc")
public class RpcClientProperties {

    /** 等待回复的超时，默认 800ms（为了演示，生产通常 1~5s）。 */
    private Duration replyTimeout = Duration.ofMillis(800);

    public Duration getReplyTimeout() {
        return this.replyTimeout;
    }

    public void setReplyTimeout(Duration replyTimeout) {
        this.replyTimeout = replyTimeout;
    }
}
