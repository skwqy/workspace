package com.example.kafka.rpc.contract;

import java.math.BigDecimal;
import java.time.Instant;

/**
 * 报价响应。
 *
 * @param sku        商品编码
 * @param unitPrice  单价
 * @param total      总价（单价 × 数量）
 * @param serverTime 被调方处理时刻
 * @param serverMs   被调方处理耗时（毫秒）
 * @param sequence   被调方累计处理序号
 */
public record QuoteResponse(String sku, BigDecimal unitPrice, BigDecimal total,
                            Instant serverTime, long serverMs, long sequence) {
}
