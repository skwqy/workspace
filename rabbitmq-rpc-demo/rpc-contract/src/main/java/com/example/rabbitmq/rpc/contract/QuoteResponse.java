package com.example.rabbitmq.rpc.contract;

import java.math.BigDecimal;

/**
 * 询价响应。
 *
 * @param sku       商品编码，原样回带
 * @param quantity  数量，原样回带
 * @param unitPrice 单价
 * @param total     总价
 * @param servedBy  处理该请求的节点，形如 {@code host:port/线程名}
 * @param serviceMs 服务端实际处理耗时（毫秒），用于把「网络 + 排队」与「业务计算」拆开
 */
public record QuoteResponse(String sku,
                            int quantity,
                            BigDecimal unitPrice,
                            BigDecimal total,
                            String servedBy,
                            long serviceMs) {
}
