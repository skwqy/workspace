package com.example.rabbitmq.rpc.client;

import java.time.Duration;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

/**
 * “异步转同步”模式的最小骨架：登记 → 阻塞 → 由另一条线程完成。
 *
 * <p>{@code RabbitTemplate} 的 {@code sendAndReceive} 内部就是这个结构（Spring AMQP 4.1.2）：
 * <ul>
 *   <li>{@code replyHolder}（{@code RabbitTemplate.java:189}）对应这里的 {@code waiters}；</li>
 *   <li>{@code doSendAndReceiveAsListener}（2053）先登记再发送，对应 {@link #call}；</li>
 *   <li>{@code onMessage}（2683）按 id 取出等待者并完成，对应 {@link #complete}。</li>
 * </ul>
 *
 * <p>与 Spring 版本的两处差别：超时在这里抛 {@link java.util.concurrent.TimeoutException}，
 * Spring 吞掉后返回 {@code null}（2819）；迟到的回复在这里返回 {@code false}，Spring 告警后拒绝且不重投（2703–2707）。
 * 完整对照见 {@code D:\ai\mq\RabbitMQ同步调用实战.md} 附录 E。
 *
 * <p>本类不注册为 bean，也没有 HTTP 入口，只作为模式的可运行参考；单元测试见 {@code ReplyBridgeTest}。
 * 实际使用时，{@code sender} 里发出请求并把 {@code id} 写进 {@code correlation_id}，
 * 收到回复的一方调用 {@link #complete}。
 *
 * @param <T> 回复类型
 */
public class ReplyBridge<T> {

    /** 交接点：correlationId → 等待中的 future。调用线程往里写，回复线程往外取。 */
    private final Map<String, CompletableFuture<T>> waiters = new ConcurrentHashMap<>();

    /**
     * 调用线程执行：登记、发出请求、阻塞等待。
     *
     * @param sender 发出请求的动作，参数是本次调用的关联 id，必须随请求带走
     * @param timeout 最长等待时间
     * @return 回复
     * @throws java.util.concurrent.TimeoutException 等待超时
     * @throws InterruptedException 等待中被中断
     */
    public T call(Consumer<String> sender, Duration timeout) throws Exception {
        String id = UUID.randomUUID().toString();
        CompletableFuture<T> future = new CompletableFuture<>();
        this.waiters.put(id, future);                                 // 1. 先登记
        try {
            sender.accept(id);                                        // 2. 再发出（id 随请求带走）
            return future.get(timeout.toMillis(), TimeUnit.MILLISECONDS);   // 3. 阻塞
        }
        finally {
            this.waiters.remove(id);                                  // 4. 成功、超时、异常都清理
        }
    }

    /**
     * 回复线程执行：按 id 找到等待者并完成。
     *
     * @param id 回复带回来的关联 id
     * @param reply 回复内容
     * @return {@code true} 表示有等待者被唤醒；{@code false} 表示调用方已经超时或已清理，这次回复没人接收
     */
    public boolean complete(String id, T reply) {
        CompletableFuture<T> future = this.waiters.get(id);           // 查表
        return future != null && future.complete(reply);
    }

    /** 当前在途的等待数，仅供测试断言“没有残留”。 */
    int pendingCount() {
        return this.waiters.size();
    }
}
