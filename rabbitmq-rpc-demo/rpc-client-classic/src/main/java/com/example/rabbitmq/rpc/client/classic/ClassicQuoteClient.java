package com.example.rabbitmq.rpc.client.classic;

import java.util.EnumMap;
import java.util.Map;

import com.example.rabbitmq.rpc.contract.QuoteRequest;
import com.example.rabbitmq.rpc.contract.QuoteResponse;
import com.example.rabbitmq.rpc.contract.RpcNames;

import org.springframework.amqp.core.Message;
import org.springframework.amqp.core.MessageProperties;
import org.springframework.amqp.rabbit.core.RabbitTemplate;
import org.springframework.amqp.support.converter.DefaultJacksonJavaTypeMapper;
import org.springframework.amqp.support.converter.MessageConverter;
import org.springframework.boot.amqp.autoconfigure.RabbitProperties;
import org.springframework.amqp.support.converter.SmartMessageConverter;
import org.springframework.beans.factory.annotation.Qualifier;
import org.springframework.core.ParameterizedTypeReference;
import org.springframework.stereotype.Service;

/**
 * 同步调用的门面：同一个请求，四种经典的 {@code sendAndReceive} 写法。
 *
 * <p>业务代码真正要写的只有 {@link #call} 里那几行；其余模式只是为了对比。
 */
@Service
public class ClassicQuoteClient {

    /** Jackson 3 转换器的 conversionHint 只认 ParameterizedTypeReference，传 Class 反序列化出来是 LinkedHashMap。 */
    private static final ParameterizedTypeReference<QuoteResponse> QUOTE_RESPONSE =
            new ParameterizedTypeReference<>() {
            };

    private final Map<Mode, RabbitTemplate> templates = new EnumMap<>(Mode.class);
    private final MessageConverter converter;
    private final LatencyRecorder recorder;
    private final RabbitProperties rabbitProperties;

    public ClassicQuoteClient(@Qualifier("directTemplate") RabbitTemplate directTemplate,
            @Qualifier("fixedReplyTemplate") RabbitTemplate fixedReplyTemplate,
            @Qualifier("tempQueueTemplate") RabbitTemplate tempQueueTemplate,
            MessageConverter converter, LatencyRecorder recorder, RabbitProperties rabbitProperties) {

        this.templates.put(Mode.CONVERT, directTemplate);
        this.templates.put(Mode.MESSAGE, directTemplate);
        this.templates.put(Mode.FIXED, fixedReplyTemplate);
        this.templates.put(Mode.TEMP_QUEUE, tempQueueTemplate);
        this.converter = converter;
        this.recorder = recorder;
        this.rabbitProperties = rabbitProperties;
    }

    public CallResult call(QuoteRequest request, Mode mode) {
        long start = System.nanoTime();
        String outcome = "ok";
        try {
            RpcReply reply = switch (mode) {
                case CONVERT, FIXED, TEMP_QUEUE -> convert(mode, this.templates.get(mode), request);
                case MESSAGE -> message(mode, this.templates.get(mode), request);
            };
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

    /**
     * 最常见的教程写法：传对象、收对象。
     *
     * <p>回复的 Java 类型这里没有写，Spring 只能去读回复消息的 {@code __TypeId__} 头 ——
     * 那是服务端填的。所以调用方必须信任该包，而且两边要有同一个类。
     */
    private RpcReply convert(Mode mode, RabbitTemplate template, QuoteRequest request) {
        Object reply = template.convertSendAndReceive(RpcNames.REQUEST_QUEUE, request);
        // 等不到回复时 Spring 返回 null 而不是抛异常
        if (reply == null) {
            throw new RpcTimeoutException(mode.id(), replyTimeoutMs());
        }
        if (!(reply instanceof QuoteResponse body)) {
            throw new RpcFailedException(mode.id(),
                    new IllegalStateException("回复被反序列化成 " + reply.getClass().getName() + "，而不是 QuoteResponse"));
        }
        return new RpcReply(body, null);
    }

    /**
     * 收发原始 Message：类型信息由调用方在本地给出，不依赖服务端写的类名。
     *
     * <p>请求 Message 不能预先写 replyTo，Spring 会断言失败（它要自己填回复地址与 correlationId）。
     */
    private RpcReply message(Mode mode, RabbitTemplate template, QuoteRequest request) {
        Message outgoing = this.converter.toMessage(request, new MessageProperties());
        Message incoming = template.sendAndReceive(RpcNames.REQUEST_QUEUE, outgoing);
        if (incoming == null) {
            throw new RpcTimeoutException(mode.id(), replyTimeoutMs());
        }
        Object typeId = incoming.getMessageProperties()
                .getHeaders()
                .get(DefaultJacksonJavaTypeMapper.DEFAULT_CLASSID_FIELD_NAME);
        QuoteResponse body = (QuoteResponse) ((SmartMessageConverter) this.converter)
                .fromMessage(incoming, QUOTE_RESPONSE);
        return new RpcReply(body, typeId == null ? null : typeId.toString());
    }

    private long replyTimeoutMs() {
        return this.rabbitProperties.getTemplate().getReplyTimeout().toMillis();
    }

    private static double round(double value) {
        return Math.round(value * 1000.0) / 1000.0;
    }
}
