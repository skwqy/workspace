package com.example.kafka.rpc.client;

import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;

import org.springframework.stereotype.Component;

import com.example.kafka.rpc.contract.QuoteResponse;

/**
 * shared 模式的等待者登记表：correlationId → 等待中的调用线程。
 * <p>
 * 三个纪律（对应 RabbitMQ 版附录 E 的模式骨架）：
 * <b>先登记、后发送</b>（顺序反了，回复会被当成"迟到"丢掉）；
 * <b>成功、超时、失败都清理</b>；
 * <b>迟到回复返回 false 并打日志</b>，没有任何线程会被唤醒——
 * 调用方只会看到超时，不知道服务端其实已经处理完。
 */
@Component
public class SharedReplyRegistry {

    private final Map<String, CompletableFuture<QuoteResponse>> waiters = new ConcurrentHashMap<>();

    public CompletableFuture<QuoteResponse> register(String correlationId) {
        CompletableFuture<QuoteResponse> future = new CompletableFuture<>();
        this.waiters.put(correlationId, future);
        return future;
    }

    public void remove(String correlationId) {
        this.waiters.remove(correlationId);
    }

    public QuoteResponse await(String correlationId, java.time.Duration timeout) {
        CompletableFuture<QuoteResponse> future = this.waiters.get(correlationId);
        if (future == null) {
            throw new IllegalStateException("等待者未登记（先 register 再发送）: " + correlationId);
        }
        try {
            return future.get(timeout.toMillis(), TimeUnit.MILLISECONDS);
        }
        catch (java.util.concurrent.TimeoutException ex) {
            throw new RpcTimeoutException("等回复超时（" + timeout.toMillis() + " ms），correlationId=" + correlationId);
        }
        catch (InterruptedException ex) {
            Thread.currentThread().interrupt();
            throw new RpcFailedException("等待回复时被中断", ex);
        }
        catch (java.util.concurrent.ExecutionException ex) {
            throw new RpcFailedException("等待回复失败", ex.getCause());
        }
        finally {
            // 纪律二：成功、超时、失败都清理
            this.remove(correlationId);
        }
    }

    /** 回复线程调用；返回 false 表示没有等待者（迟到回复或别人的回复）。 */
    public boolean complete(String correlationId, QuoteResponse reply) {
        CompletableFuture<QuoteResponse> future = this.waiters.get(correlationId);
        return future != null && future.complete(reply);
    }

    public long inFlight() {
        return this.waiters.size();
    }
}
