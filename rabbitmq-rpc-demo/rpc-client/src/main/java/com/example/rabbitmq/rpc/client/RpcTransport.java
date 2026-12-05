package com.example.rabbitmq.rpc.client;

import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.QuoteResponse;

/**
 * 手动实现的 AMQP 0-9-1 同步调用：不借助 Spring 的 sendAndReceive，
 * 直接用 Channel 完成「订阅伪队列 → 发布 → 取回复」三步，用来证明机制本身。
 */
public interface RpcTransport {

    QuoteResponse call(QuoteRequest request);
}
