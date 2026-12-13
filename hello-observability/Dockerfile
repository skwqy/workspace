# =====================================================================================
# hello-observability 运行镜像
#   要点：链路走 OTel SDK（spring-boot-starter-opentelemetry），SDK/导出在应用进程内，
#         不再需要外挂 javaagent —— 镜像里没有 otel-agent 目录，也不改启动命令。
#   注意：不要加 "# syntax=docker/dockerfile:1"，否则构建会强制联网拉 frontend 镜像。
# =====================================================================================

# ---- 阶段一：把 fat jar 解压成"依赖层 + 代码层"，利用镜像层缓存 ----
FROM eclipse-temurin:25-jre AS builder
WORKDIR /builder
ARG JAR_FILE=target/*.jar
COPY ${JAR_FILE} application.jar
RUN java -Djarmode=tools -jar application.jar extract --layers --destination extracted

# ---- 阶段二：运行镜像 ----
FROM eclipse-temurin:25-jre
RUN useradd --system --create-home app \
 && mkdir -p /var/log/app \
 && chown -R app:app /var/log/app

USER app
WORKDIR /application
COPY --from=builder /builder/extracted/dependencies/ ./
COPY --from=builder /builder/extracted/spring-boot-loader/ ./
COPY --from=builder /builder/extracted/snapshot-dependencies/ ./
COPY --from=builder /builder/extracted/application/ ./

# 链路身份与出口：这些 OTEL_* 环境变量由 Boot 的 EnvironmentPostProcessor 自动映射成
# management.opentelemetry.* 属性（addFirst，优先级高于 application.yml），含义与 OTel 标准一致
ENV TZ=Asia/Shanghai \
    LOG_PATH=/var/log/app \
    APP_ENV=dev \
    OTEL_EXPORTER_OTLP_ENDPOINT=http://otel-collector:4317 \
    OTEL_EXPORTER_OTLP_PROTOCOL=grpc \
    OTEL_EXPORTER_OTLP_TIMEOUT=5000 \
    OTEL_TRACES_EXPORTER=otlp \
    OTEL_METRICS_EXPORTER=none \
    OTEL_LOGS_EXPORTER=none \
    OTEL_TRACES_SAMPLER=parentbased_traceidratio \
    OTEL_TRACES_SAMPLER_ARG=1.0 \
    OTEL_PROPAGATORS=tracecontext,baggage \
    JAVA_TOOL_OPTIONS="-XX:MaxRAMPercentage=75.0 -XX:+ExitOnOutOfMemoryError -Dfile.encoding=UTF-8"

# 架构决策（写在这里，防止后人"顺手"打开）：
#   OTEL_SERVICE_NAME / OTEL_RESOURCE_ATTRIBUTES 不再需要 ——
#   service.name 由 spring.application.name 自动贡献，service.namespace 由 spring.application.group 兜底。
#   OTEL_METRICS_EXPORTER=none —— 指标交给 Micrometer + Prometheus（pull），不走 OTLP
#   OTEL_LOGS_EXPORTER=none    —— 日志交给 Logback + Filebeat（旁路），不走 OTLP
#   两个都打开会让同一份数据出现两条通道、两套口径，是这类架构最常见的事故源。
#   （application.yml 里还把 management.otlp.metrics.export.enabled /
#    management.logging.export.otlp.enabled 双保险关死，防"裸跑时旁门默认开启"）

ENTRYPOINT ["java", "-jar", "application.jar"]
