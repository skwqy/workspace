package com.example.rabbitmq.rpc.client.classic;

import java.util.LinkedHashMap;
import java.util.Map;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.http.converter.HttpMessageNotReadableException;
import org.springframework.web.bind.annotation.ExceptionHandler;
import org.springframework.web.bind.annotation.RestControllerAdvice;

/**
 * 把失败翻译成 HTTP 状态码：超时 504、传输/转换失败 502、参数错 400。
 *
 * <p>注意：服务端抛异常时根本不会回复，所以调用方看到的是 504 而不是 500 ——
 * 这是 MQ 同步调用与 HTTP 调用最大的语义差异。
 */
@RestControllerAdvice
public class RpcExceptionAdvice {

    private static final Logger log = LoggerFactory.getLogger(RpcExceptionAdvice.class);

    @ExceptionHandler(RpcTimeoutException.class)
    public ResponseEntity<Map<String, Object>> onTimeout(RpcTimeoutException ex) {
        log.warn("同步调用超时: {}", ex.getMessage());
        return ResponseEntity.status(HttpStatus.GATEWAY_TIMEOUT).body(body("timeout", ex.getMessage(), ex.getMode()));
    }

    @ExceptionHandler(RpcFailedException.class)
    public ResponseEntity<Map<String, Object>> onFailed(RpcFailedException ex) {
        log.warn("同步调用失败: {}", ex.getMessage(), ex);
        return ResponseEntity.status(HttpStatus.BAD_GATEWAY).body(body("transport_error", ex.getMessage(), ex.getMode()));
    }

    @ExceptionHandler(IllegalArgumentException.class)
    public ResponseEntity<Map<String, Object>> onBadRequest(IllegalArgumentException ex) {
        return ResponseEntity.badRequest().body(body("bad_request", ex.getMessage(), null));
    }

    @ExceptionHandler(HttpMessageNotReadableException.class)
    public ResponseEntity<Map<String, Object>> onUnreadable(Exception ex) {
        return ResponseEntity.badRequest().body(body("bad_request", "请求体无法解析: " + ex.getMessage(), null));
    }

    private Map<String, Object> body(String error, String message, String mode) {
        Map<String, Object> body = new LinkedHashMap<>();
        body.put("error", error);
        body.put("message", message);
        if (mode != null) {
            body.put("mode", mode);
        }
        return body;
    }
}
