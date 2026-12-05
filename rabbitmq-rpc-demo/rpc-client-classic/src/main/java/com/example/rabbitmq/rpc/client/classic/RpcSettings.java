package com.example.rabbitmq.rpc.client.classic;

import com.example.rabbitmq.rpc.contract.QuoteResponse;
import com.example.rabbitmq.rpc.contract.RpcNames;

import org.springframework.boot.context.properties.ConfigurationProperties;

/**
 * 经典客户端自己的两个参数；超时、连接等一律走 Boot 的 {@code spring.rabbitmq.*}。
 *
 * @param fixedReplyQueue {@link Mode#FIXED} 用的命名回复队列，一实例一个
 * @param trustedPackage   {@link Mode#CONVERT} 反序列化回复时信任的包；留空则不信任任何业务包，用于演示失败
 */
@ConfigurationProperties("demo.rpc")
public record RpcSettings(String fixedReplyQueue, String trustedPackage) {

    public RpcSettings {
        if (fixedReplyQueue == null || fixedReplyQueue.isBlank()) {
            fixedReplyQueue = RpcNames.FIXED_REPLY_QUEUE_CLASSIC;
        }
        trustedPackage = trustedPackage == null ? QuoteResponse.class.getPackageName() : trustedPackage.trim();
    }
}
