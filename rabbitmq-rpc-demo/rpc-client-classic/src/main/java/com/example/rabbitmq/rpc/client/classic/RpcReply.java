package com.example.rabbitmq.rpc.client.classic;

import com.example.rabbitmq.rpc.contract.QuoteResponse;

/**
 * 一次调用的回复。
 *
 * @param body   业务对象
 * @param typeId 回复消息里的 {@code __TypeId__} 头（服务端写入的具体类名）；只有收原始 Message 的模式能看到，其余为 null
 */
public record RpcReply(QuoteResponse body, String typeId) {
}
