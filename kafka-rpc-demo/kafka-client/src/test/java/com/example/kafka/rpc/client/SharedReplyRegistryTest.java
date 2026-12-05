package com.example.kafka.rpc.client;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;

import java.time.Duration;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;

import org.junit.jupiter.api.Test;

import com.example.kafka.rpc.contract.QuoteResponse;

class SharedReplyRegistryTest {

    private final SharedReplyRegistry registry = new SharedReplyRegistry();

    private static QuoteResponse response(String sku) {
        return new QuoteResponse(sku, java.math.BigDecimal.TEN, java.math.BigDecimal.TEN,
                java.time.Instant.now(), 5, 1);
    }

    @Test
    void completeWakesWaitingThread() throws Exception {
        String id = "c-1";
        this.registry.register(id);
        try (ExecutorService executor = Executors.newSingleThreadExecutor()) {
            CompletableFuture<Void> completing = CompletableFuture.runAsync(() -> {
                try {
                    Thread.sleep(100);
                }
                catch (InterruptedException ex) {
                    Thread.currentThread().interrupt();
                }
                this.registry.complete(id, response("SKU-1"));
            }, executor);
            QuoteResponse reply = this.registry.await(id, Duration.ofSeconds(2));
            completing.get(2, TimeUnit.SECONDS);
            assertThat(reply.sku()).isEqualTo("SKU-1");
        }
        assertThat(Long.valueOf(this.registry.inFlight())).isZero();
    }

    @Test
    void timeoutThrowsAndCleansUp() {
        String id = "c-2";
        this.registry.register(id);
        long start = System.nanoTime();
        assertThatThrownBy(() -> this.registry.await(id, Duration.ofMillis(80)))
                .isInstanceOf(RpcTimeoutException.class)
                .hasMessageContaining("80");
        long elapsedMs = (System.nanoTime() - start) / 1_000_000;
        assertThat(elapsedMs).isBetween(60L, 2_000L);
        // 等待者已清理：迟到的回复不再有人接收
        assertThat(this.registry.complete(id, response("SKU-1"))).isFalse();
        assertThat(Long.valueOf(this.registry.inFlight())).isZero();
    }

    @Test
    void lateReplyReturnsFalseAndWakesNobody() {
        assertThat(this.registry.complete("no-such-id", response("SKU-1"))).isFalse();
    }

    @Test
    void awaitWithoutRegisterFailsFast() {
        assertThatThrownBy(() -> this.registry.await("ghost", Duration.ofMillis(10)))
                .isInstanceOf(IllegalStateException.class)
                .hasMessageContaining("先 register 再发送");
    }
}
