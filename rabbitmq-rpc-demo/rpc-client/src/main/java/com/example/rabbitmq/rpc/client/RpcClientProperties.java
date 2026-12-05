package com.example.rabbitmq.rpc.client;

import java.time.Duration;

import com.example.rabbitmq.rpc.contract.RpcNames;

import org.springframework.boot.context.properties.ConfigurationProperties;

/**
 * 客户端可调参数。
 *
 * @param replyTimeout    等回复的超时时间；超过就返回 null（Spring 不抛异常），由上层决定怎么处理
 * @param fixedReplyQueue 模式三的固定回复队列名，必须「一实例一个」
 */
@ConfigurationProperties("demo.rpc")
public record RpcClientProperties(Duration replyTimeout, String fixedReplyQueue) {

    public RpcClientProperties {
        if (replyTimeout == null) {
            replyTimeout = Duration.ofMillis(800);
        }
        if (fixedReplyQueue == null || fixedReplyQueue.isBlank()) {
            fixedReplyQueue = RpcNames.FIXED_REPLY_QUEUE;
        }
    }
}
