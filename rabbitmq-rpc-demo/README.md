# rabbitmq-rpc-demo

用 RabbitMQ 做**同步调用**（RPC over AMQP 0-9-1）的可运行示例，Spring Boot **4.1.2** + JDK **25** + Spring AMQP **4.1.2** + RabbitMQ **4.4**。

一个请求，四种传输形态，可直接对比延迟与实现代价：

| 模式 | 回复地址 | 回复消费者 | 说明 |
|---|---|---|---|
| `direct` | `amq.rabbitmq.reply-to` | Spring 共享容器（`DirectReplyToMessageListenerContainer`） | 默认最优路径，生产推荐 |
| `temp` | `amq.rabbitmq.reply-to` | 每次调用临时 `basicConsume` / `basicCancel` | 关掉共享容器后的行为，多一次往返 |
| `fixed` | 命名队列 `rpc.quote.reply.client-a` | 常驻 `SimpleMessageListenerContainer` | 老方案，队列必须一实例一个 |
| `raw` | `amq.rabbitmq.reply-to` | 手写 `Channel.basicConsume` | 不用 `RabbitTemplate`，证明机制本身 |

## 目录

```
rabbitmq-rpc-demo/
├── compose.yaml            # RabbitMQ 4.4（5672 / 15672，只绑 127.0.0.1）
├── rpc-contract/           # 共享报文：QuoteRequest / QuoteResponse / 队列名常量（零依赖）
├── rpc-server/             # 被调方：@RabbitListener 消费 → 返回值自动回复（8081）
├── rpc-client/             # 调用方：REST → RabbitTemplate.sendAndReceive（8080）
└── postman/                # 接口集合
```

## 快速开始

```bash
# 1. 起 broker
cp .env.example .env        # 首次；改掉默认密码
docker compose up -d
docker compose ps           # 等 (healthy)

# 2. 构建
mvn -q -DskipTests package

# 3. 起被调方、调用方（两个终端）
java -jar rpc-server/target/rpc-server-1.0.0.jar
java -jar rpc-client/target/rpc-client-1.0.0.jar

# 4. 调一次
curl -s -X POST 'http://127.0.0.1:8080/api/quote?mode=direct' \
  -H 'Content-Type: application/json' -d '{"sku":"SKU-1","quantity":3}'

# 5. 看耗时分布
curl -s http://127.0.0.1:8080/api/stats
```

## 接口

| 方法 | 路径 | 说明 |
|---|---|---|
| POST | `/api/quote?mode=direct\|temp\|fixed\|raw` | 发一次同步调用，返回回复 + 端到端耗时 |
| GET | `/api/stats` | 按模式的样本数、ok/timeout/error、p50/p95/p99/max |
| GET | `/api/info` | 当前超时、队列名、可用模式 |
| GET | `/server/stats` | 被调方处理的条数、平均/最大服务端耗时 |

### 三个可直接复现的实验

```bash
# A. 服务端慢于客户端超时（默认 800ms）→ 504
curl -s -X POST 'http://127.0.0.1:8080/api/quote?mode=direct' \
  -H 'Content-Type: application/json' -d '{"sku":"SKU-1","quantity":1,"delayMs":2000}'

# B. 服务端抛异常 → 调用方同样只看到 504（异常不会变成错误响应）
curl -s -X POST 'http://127.0.0.1:8080/api/quote?mode=direct' \
  -H 'Content-Type: application/json' -d '{"sku":"FAIL","quantity":1}'

# C. 停掉被调方再调用 → 请求进队列无人消费，调用方超时，消息仍留在队列里
```

## 观测点

- 被调方日志会打印 `replyTo=amq.rabbitmq.reply-to.<guid>`：这是 broker 把客户端写的 `amq.rabbitmq.reply-to` **改写**后的真实地址，也是 Direct Reply-To 的核心证据。
- 管理台 <http://127.0.0.1:15672> → Connections 里看 `channels` 数量：`direct` 模式稳态下是固定的几个（容器复用），`temp` 模式每次调用都会短暂多一个消费者。
- `rabbitmqctl list_queues name messages consumers` 里**看不到** `amq.rabbitmq.reply-to`：它不是真实队列，不落元数据、不缓冲消息。

## 实测

单机 Docker（RabbitMQ 4.4）、每模式 200 次、应用内计时：

| 模式 | p50 | p95 | p99 |
|---|---|---|---|
| `fixed` | 5.07 ms | 6.75 ms | 8.29 ms |
| `direct` | 5.56 ms | 8.89 ms | 16.28 ms |
| `raw` | 6.06 ms | 8.23 ms | 13.28 ms |
| `temp` | 7.11 ms | 10.48 ms | 18.19 ms |

`temp` 稳定慢 1.5~2 ms，正是每次 `basic.consume` + `basic.cancel` 的两次往返。完整分析见 `D:\ai\mq\RabbitMQ同步调用实战.md`。

## 注意

- 两种 Direct Reply-To 模式要求 `reply_to` 走默认交换机，且回复消费者必须 `autoAck=true`；违反会收到 `precondition_failed`。
- `fixed` 模式的回复队列**不能多实例共用**，否则会串消息；生产上拼实例名。
- 服务端业务异常默认不会回复，调用方只能超时；需要明确错误语义时，应返回带错误码的响应对象，而不是抛异常。
- 本示例把 `demo.rpc.reply-timeout` 设成 800ms 是为了方便演示超时；生产上通常 1~5s，并且要小于上游 HTTP 超时。

## 升级到 Boot 4 时踩过的三个坑

1. **`long` 字段不能缺省**：Boot 4 的 Jackson 3 默认 `FAIL_ON_NULL_FOR_PRIMITIVES`，JSON 少一个 `delayMs` 直接 400。改用 `Long`。
2. **`setReplyQueue(Queue)` 已移除**：Spring AMQP 4.x 用 `setReplyAddress(String)`，纯队列名走默认交换机。
3. **Jackson 3 转换器的 hint 只认 `ParameterizedTypeReference`**：传 `Class` 会被忽略，反序列化成 `LinkedHashMap`。`raw` 模式第一次实现时就栽在这里。
