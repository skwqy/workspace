package com.example.rabbitmq.rpc.contract;

/**
 * 询价请求。
 *
 * @param sku      商品编码；传 {@code FAIL} 可触发服务端抛异常，用于演示「异常不会变成错误响应」
 * @param quantity 数量，必须大于 0
 * @param delayMs  服务端人为延迟毫秒数，用于演示调用方超时；可不传，等价于 0。
 *                 用包装类型是为了允许 JSON 里缺省该字段（Boot 4 的 Jackson 3 默认拒绝把 null 塞进基本类型）
 */
public record QuoteRequest(String sku, int quantity, Long delayMs) {

    public QuoteRequest(String sku, int quantity) {
        this(sku, quantity, 0L);
    }

    /** 空安全的延迟读数，调用方不必自己判空。 */
    public long delayMillis() {
        return this.delayMs == null ? 0L : this.delayMs;
    }
}
