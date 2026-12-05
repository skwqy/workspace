package com.example.rabbitmq.rpc.client;

import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

/**
 * 不连 broker，只验证“异步转同步”骨架的三种结局：正常唤醒、超时、迟到回复，外加并发不串号。
 */
class ReplyBridgeTest {

    private final ReplyBridge<String> bridge = new ReplyBridge<>();

    @Test
    void replyFromAnotherThreadWakesTheCaller() throws Exception {
        String reply = this.bridge.call(id -> Thread.startVirtualThread(() -> {
            sleep(50);
            assertTrue(this.bridge.complete(id, "PONG"));
        }), Duration.ofSeconds(2));

        assertEquals("PONG", reply);
        assertEquals(0, this.bridge.pendingCount());
    }

    @Test
    void timeoutThrowsAndTheLateReplyIsIgnored() throws Exception {
        CountDownLatch lateReplyArrived = new CountDownLatch(1);

        assertThrows(TimeoutException.class, () -> this.bridge.call(id -> Thread.startVirtualThread(() -> {
            sleep(150);
            assertFalse(this.bridge.complete(id, "LATE"), "调用方已经超时，迟到的回复不应该唤醒任何人");
            lateReplyArrived.countDown();
        }), Duration.ofMillis(50)));

        assertTrue(lateReplyArrived.await(2, TimeUnit.SECONDS));
        assertEquals(0, this.bridge.pendingCount());
    }

    @Test
    void senderFailureStillRemovesTheWaiter() {
        assertThrows(IllegalStateException.class, () -> this.bridge.call(id -> {
            throw new IllegalStateException("publish failed");
        }, Duration.ofSeconds(1)));

        assertFalse(this.bridge.complete("any", "x"));
        assertEquals(0, this.bridge.pendingCount());
    }

    @Test
    void concurrentCallsDoNotCross() throws Exception {
        int calls = 20;
        try (ExecutorService executor = Executors.newVirtualThreadPerTaskExecutor()) {
            List<Future<String>> results = new ArrayList<>();
            for (int i = 0; i < calls; i++) {
                String expected = "reply-" + i;
                results.add(executor.submit(() -> this.bridge.call(id -> Thread.startVirtualThread(() -> {
                    sleep(Math.floorMod(id.hashCode(), 40));
                    assertTrue(this.bridge.complete(id, expected));
                }), Duration.ofSeconds(2))));
            }
            for (int i = 0; i < calls; i++) {
                assertEquals("reply-" + i, results.get(i).get());
            }
        }
        assertEquals(0, this.bridge.pendingCount());
    }

    private static void sleep(long millis) {
        try {
            Thread.sleep(millis);
        }
        catch (InterruptedException ex) {
            Thread.currentThread().interrupt();
        }
    }
}
