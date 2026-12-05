package com.example.kafka.rpc.contract;

/**
 * 报价请求。与服务端约定：{@code sku=FAIL} 时服务端抛异常不回复（模拟业务失败）。
 *
 * @param sku      商品编码
 * @param quantity 数量
 * @param delayMs  服务端模拟处理耗时（毫秒），用于演示超时；用包装类型以便区分"未传"
 */
public record QuoteRequest(String sku, int quantity, Long delayMs) {
}
