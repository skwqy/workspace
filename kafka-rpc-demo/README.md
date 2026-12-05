# kafka-rpc-demo

在 Kafka 上实现「同步调用」（Request-Reply over Kafka）的可运行示例，与
`rabbitmq-rpc-demo` 互为参照：**同一个报价服务、同一套 REST 语义、同一个错误模型**，
只是底层从 RabbitMQ 换成 Kafka 4.0（KRaft）。

Kafka 没有 broker 侧的临时队列/伪队列，回复通道只能是一条**真实的 Topic**，
关联（"这条回复是谁要的"）只能靠**应用层的 correlationId 头**——这是两种 MQ 在
RPC 场景的本质差距，整个示例都在围绕这一点展开。

## 工程结构

```
kafka-rpc-demo/
├── kafka-contract/         # 契约：QuoteRequest / QuoteResponse / RpcTopics（Topic 名与头名）
├── kafka-server/           # 被调方（8091）：监听请求 Topic，读 replyTo/correlationId 头后回帖
├── kafka-client/           # 调用方（8090）：REST → ?mode= 切换三种 Request-Reply 形态
├── postman/                # 接口集合
└── scripts/smoke.sh        # 一键跑一遍各模式 + 失败语义
```

## 三种模式

```bash
curl -X POST 'http://127.0.0.1:8090/api/quote?mode=replying' \
  -H 'Content-Type: application/json' -d '{"sku":"SKU-1","quantity":3}'
```

`mode` 可选 `replying | shared | raw`，默认 `replying`；传错值返回 400。

| 模式 | 客户端实现 | 回复怎么回来 |
|---|---|---|
| `replying` | Spring 官方 `ReplyingKafkaTemplate`：自动生成 correlationId、内置回复消费容器 | 回复 Topic + correlationId 头，模板内部按头匹配 future |
| `shared` | 手工复刻模板机制：`KafkaTemplate` 手拼头发送 + `SharedReplyRegistry` 登记等待 | 常驻 `@KafkaListener` 消费回复 Topic，按 correlationId 调 `complete` 唤醒 |
| `raw` | 原生 `KafkaProducer`/`KafkaConsumer`，手工 JSON、手工头 | `assign + endOffsets + seek` 站到分区末尾，poll 循环里按 correlationId 过滤 |

**为什么没有 RabbitMQ 版 `temp` 模式的对应物**：每次调用现建一个 Topic 是秒级操作，
还会向全集群广播元数据；Kafka 上这条路根本不可行。

**服务端对三种模式完全无感知**：协议只有一条——请求记录带
`kafka_replyTopic`（回复去哪）和 `kafka_correlationId`（谁要的）两个头，
被调方原样带回。

## 数据资产（Topic / 消费组）

| 资产 | 说明 |
|---|---|
| Topic `rpc.quote.request`（3 分区） | 请求；key=sku，同 sku 落同一分区 |
| Topic `rpc.quote.reply`（3 分区） | 回复；所有模式共用 |
| 消费组 `quote-server` | 被调方，concurrency=3 |
| 消费组 `rpc-quote-reply-replying` | replying 模板内置回复容器 |
| 消费组 `rpc-quote-reply-replying` 与 `rpc-quote-reply-shared` 是**不同组** | 各自收到**每一条**回复，按 correlationId 筛出自己的——这是共享回复 Topic 的固有广播代价 |
| raw 模式 | 不入组：`assign()` 直连分区，组 id 仅作展示用 |

## 快速开始

```bash
# 0. Kafka 用 study-stack 的（apache/kafka:4.0.0，宿主机 127.0.0.1:9092）
cd /d/code/workspace/docker-stacks/study-stack && docker compose up -d kafka

# 1. 构建
cd /d/code/workspace/kafka-rpc-demo && mvn -o package -DskipTests

# 2. 起被调方、调用方（各自一个终端）
java -jar kafka-server/target/kafka-server-1.0.0.jar   # 8091
java -jar kafka-client/target/kafka-client-1.0.0.jar   # 8090

# 或一键冒烟
bash scripts/smoke.sh
```

Topic 由 `KafkaAdmin` 在应用启动时自动申报（`NewTopic` bean），无需手工建。

## 接口

| 方法 | 路径 | 说明 |
|---|---|---|
| POST | `/api/quote?mode=replying\|shared\|raw` | 同步调用；请求体 `{"sku":"SKU-1","quantity":3,"delayMs":2000}` |
| GET | `/api/info` | 模式列表与超时配置 |
| GET | `/api/stats` | 分模式 p50/p95/p99 与结果计数 |
| GET | `8091/server/stats` | 被调方处理条数、平均/最大服务端耗时 |

约定语义：`sku=FAIL` → 服务端抛异常不回复（调用方只能超时）；`delayMs=2000` → 服务端慢处理（触发 800ms 超时）。

## 错误语义（与 rabbitmq-rpc-demo 对齐）

| 情形 | HTTP | body |
|---|---|---|
| 未知 mode / 参数不合法 | 400 | `invalid_mode` / `invalid_parameter` |
| 等回复超时 | 504 | `rpc_timeout`（此时服务端可能已处理完，回复只是没人等了） |
| 发送失败 / 传输失败 | 502 | `rpc_failed` |

## 实测（单机 Docker Kafka，每模式 200 次，预热 5 次）

| 模式 | p50 | p95 | p99 | 结果 |
|---|---|---|---|---|
| `shared` | 10.29 ms | 11.92 ms | 13.20 ms | 200/200 |
| `replying` | 10.84 ms | 12.59 ms | 13.81 ms | 200/200 |
| `raw` | 17.58 ms | 20.11 ms | 21.26 ms | 200/200 |

- `raw` 慢的部分是每次调用 `endOffsets`（一次网络往返）+ synchronized 串行（KafkaConsumer 非线程安全）：20 并发 replying 1.16s vs raw 1.68s。
- 服务端平均处理 5.61 ms；日志里每个请求的 `correlationId` 是可读 UUID（`setBinaryCorrelation(false)`，默认是 16 字节二进制）。

## 踩坑实录（都有源码/日志证据）

1. **Boot 4 的 Kafka 自动配置在独立模块**——只加 `spring-kafka` 报 `KafkaTemplate` bean 缺失，pom 必须加 `spring-boot-kafka`。
2. **Jackson 3 的序列化器叫 `JacksonJsonSerializer`/`JacksonJsonDeserializer`**（`JsonSerializer` 是 Jackson 2 的）；Jackson 3 的注解包**仍然是 `com.fasterxml.jackson.annotation`**（如 `@JsonValue`），数据类包才是 `tools.jackson`。
3. **4.1.1 里 `RequestReplyFuture.getReplyPayload()` 已移除**——它现在就是 `CompletableFuture<ConsumerRecord<K,R>>`，直接 `get(...).value()`。
4. **超时语义与 RabbitTemplate 相反**：模板超时是 `completeExceptionally(KafkaReplyTimeoutException)`（`ReplyingKafkaTemplate.java` 460 行），不是返回 null。另外调用线程 `future.get(timeout)` 的 JDK 超时可能比模板内部调度器早到几毫秒，两个都要接住。
5. **`seekToEnd` 是懒生效的**（要等下一次 poll），raw 模式必须用 `endOffsets() + seek()` 显式定位，否则回复先于位置就绪被跳过，调用只能超时。
6. **`fetch.max.wait.ms` 默认 500ms**：raw 模式等回复时，broker 会把"空 fetch"拉满 500ms 才放行，p50 稳定 444ms；调到 50ms 后降到 23ms（`ReplyingKafkaTemplate` 的容器同样受此影响，但它的消费是常驻的、无此症状）。
7. **强杀实例后消费组要 15~45s 才稳定**：进程被 kill 时消费者来不及发 LeaveGroup，broker 要等 `session.timeout.ms` 才把它踢出组；这期间新实例的回复容器**没有分区分配**，replying/shared 全部超时（实测一个实例重启后 41/200 超时，日志可见"请求入组 → 15 秒后才完成分配"）。**raw 的 `assign()` 不入组，完全免疫**。生产上要么优雅停机、要么调小 session.timeout、要么用 static membership。
8. **服务端毒消息**：`sku=FAIL` 抛异常后，Kafka 默认错误处理器重试若干次后跳过继续（日志可见同一条 offset 重复消费），不像 RabbitMQ 版那样配了 DLX；调用方都以超时感知失败。
9. **KafkaTemplate 有两个候选 bean**（自建的 + `ReplyingKafkaTemplate` 继承来的），注入要 `@Qualifier("rpcRequestTemplate")`。

## 与 rabbitmq-rpc-demo 的对照结论

| 维度 | RabbitMQ | Kafka |
|---|---|---|
| 回复通道 | broker 内建伪队列（Direct Reply-To）或真实队列，**独占、即用即弃** | 真实 Topic，多消费组广播，客户端自己筛 |
| 关联机制 | correlationId（broker 不参与匹配） | correlationId 头（broker 同样不参与匹配） |
| 临时回复通道 | 有（amq.gen-* / 伪队列） | 无，也不可行 |
| 客户端并发等待 | 每调用占一线程 | 同（sync-over-async 骨架一致，见 RabbitMQ 版文档附录 E） |
| 组再平衡 | 无此概念 | 重启/扩缩容时回复消费会中断数十秒 |
| 最快路径实测 | direct 5.56 ms（同机同口径） | replying 10.84 ms |

结论不变：**Kafka 不是为 RPC 而生的**。要模拟同步调用，`ReplyingKafkaTemplate` 可用且不难用，
但回复通道的独占性、临时性、低延迟这三个它都缺，代价由客户端承担。
