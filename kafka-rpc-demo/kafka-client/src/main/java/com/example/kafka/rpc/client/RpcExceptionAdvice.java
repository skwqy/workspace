package com.example.kafka.rpc.client;

import org.springframework.http.HttpStatus;
import org.springframework.http.ProblemDetail;
import org.springframework.web.bind.annotation.ExceptionHandler;
import org.springframework.web.bind.annotation.RestControllerAdvice;
import org.springframework.web.method.annotation.MethodArgumentTypeMismatchException;

/**
 * 错误语义与 RabbitMQ 版对齐：
 * <ul>
 * <li>未知 mode / 请求体不合法 → 400；</li>
 * <li>等回复超时 → 504（注意此时服务端可能已经处理完，回复只是没人等了）；</li>
 * <li>发送失败 / 其他传输失败 → 502。</li>
 * </ul>
 */
@RestControllerAdvice
public class RpcExceptionAdvice {

    @ExceptionHandler(RpcTimeoutException.class)
    public ProblemDetail timeout(RpcTimeoutException ex) {
        ProblemDetail detail = ProblemDetail.forStatusAndDetail(HttpStatus.GATEWAY_TIMEOUT, ex.getMessage());
        detail.setTitle("rpc_timeout");
        return detail;
    }

    @ExceptionHandler(RpcFailedException.class)
    public ProblemDetail failed(RpcFailedException ex) {
        ProblemDetail detail = ProblemDetail.forStatusAndDetail(HttpStatus.BAD_GATEWAY, ex.getMessage());
        detail.setTitle("rpc_failed");
        return detail;
    }

    @ExceptionHandler(IllegalArgumentException.class)
    public ProblemDetail badMode(IllegalArgumentException ex) {
        ProblemDetail detail = ProblemDetail.forStatusAndDetail(HttpStatus.BAD_REQUEST, ex.getMessage());
        detail.setTitle("invalid_mode");
        return detail;
    }

    @ExceptionHandler(MethodArgumentTypeMismatchException.class)
    public ProblemDetail badParam(MethodArgumentTypeMismatchException ex) {
        ProblemDetail detail = ProblemDetail.forStatusAndDetail(HttpStatus.BAD_REQUEST,
                "参数不合法: " + ex.getName());
        detail.setTitle("invalid_parameter");
        return detail;
    }
}
