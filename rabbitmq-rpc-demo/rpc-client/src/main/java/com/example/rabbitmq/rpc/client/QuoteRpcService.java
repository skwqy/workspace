package com.example.rabbitmq.rpc.client;

import java.util.EnumMap;
import java.util.Map;

import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.QuoteResponse;
import com.example.rabbitmq.rpc.contract.RpcNames;

import org.springframework.amqp.rabbit.core.RabbitTemplate;
import org.springframework.beans.factory.annotation.Qualifier;
import org.springframework.core.ParameterizedTypeReference;
import org.springframework.stereotype.Service;

/**
 * 同步调用的门面：同一个请求，五种传输形态。
 */
@Service
public class QuoteRpcService {

    private static final ParameterizedTypeReference<QuoteResponse> QUOTE_RESPONSE =
            new ParameterizedTypeReference<>() {
            };

    private final Map<Mode, RabbitTemplate> templates = new EnumMap<>(Mode.class);
    private final Map<Mode, RpcTransport> transports = new EnumMap<>(Mode.class);
    private final LatencyRecorder recorder;
    private final RpcClientProperties properties;

    public QuoteRpcService(@Qualifier("directReplyToTemplate") RabbitTemplate directReplyToTemplate,
            @Qualifier("tempConsumerTemplate") RabbitTemplate tempConsumerTemplate,
            @Qualifier("fixedReplyTemplate") RabbitTemplate fixedReplyTemplate,
            @Qualifier("rawAmqpRpcClient") RpcTransport rawTransport,
            @Qualifier("replyBridgeRpcClient") RpcTransport bridgeTransport,
            LatencyRecorder recorder, RpcClientProperties properties) {

        this.templates.put(Mode.DIRECT, directReplyToTemplate);
        this.templates.put(Mode.TEMP, tempConsumerTemplate);
        this.templates.put(Mode.FIXED, fixedReplyTemplate);
        this.transports.put(Mode.RAW, rawTransport);
        this.transports.put(Mode.BRIDGE, bridgeTransport);
        this.recorder = recorder;
        this.properties = properties;
    }

    public CallResult call(QuoteRequest request, Mode mode) {
        long start = System.nanoTime();
        String outcome = "ok";
        try {
            QuoteResponse reply;
            if (this.transports.containsKey(mode)) {
                reply = this.transports.get(mode).call(request);
            }
            else {
                reply = this.templates.get(mode)
                        .convertSendAndReceiveAsType("", RpcNames.REQUEST_QUEUE, request, QUOTE_RESPONSE);
            }

            // 关键语义：等不到回复时 Spring 返回 null 而不是抛异常（RabbitTemplate#exchangeMessages）
            if (reply == null) {
                outcome = "timeout";
                throw new RpcTimeoutException(mode.id(), this.properties.replyTimeout().toMillis());
            }
            return new CallResult(mode, reply, round((System.nanoTime() - start) / 1000.0 / 1000.0));
        }
        catch (RpcTimeoutException ex) {
            outcome = "timeout";
            throw ex;
        }
        catch (RpcFailedException ex) {
            outcome = "error";
            throw ex;
        }
        catch (RuntimeException ex) {
            outcome = "error";
            throw new RpcFailedException(mode.id(), ex);
        }
        finally {
            this.recorder.record(mode.id(), (System.nanoTime() - start) / 1000L, outcome);
        }
    }

    private static double round(double value) {
        return Math.round(value * 1000.0) / 1000.0;
    }
}
