#!/usr/bin/env bash
# 需要 broker + rpc-server + rpc-client 都在跑（见 README「快速开始」）
# 输出：四种模式的往返耗时、失败语义、队列现状
set -u
BASE=${BASE:-http://127.0.0.1:8080}
SERVER=${SERVER:-http://127.0.0.1:8081}
ROUNDS=${ROUNDS:-30}

call() { # $1=mode $2=json  -> 打印 http 状态与响应体
  curl -s --max-time 5 -o /tmp/rpc-out.json -w '%{http_code}' \
    -X POST "$BASE/api/quote?mode=$1" -H 'Content-Type: application/json' -d "$2"
  printf ' '
  cat /tmp/rpc-out.json
  echo
}

echo "== 0. 预热（第一次调用含容器/连接建立，单独看） =="
printf '%-7s ' direct; call direct '{"sku":"SKU-1","quantity":1}'

echo
echo "== 1. 四种模式各 ${ROUNDS} 次顺序调用 =="
for m in direct temp fixed raw; do
  printf '%-7s ' "$m"
  ok=0; fail=0
  for i in $(seq 1 "$ROUNDS"); do
    code=$(curl -s --max-time 5 -o /dev/null -w '%{http_code}' \
      -X POST "$BASE/api/quote?mode=$m" -H 'Content-Type: application/json' \
      -d '{"sku":"SKU-1","quantity":3}')
    [ "$code" = "200" ] && ok=$((ok+1)) || fail=$((fail+1))
  done
  echo "ok=$ok fail=$fail"
done

echo
echo "== 2. 服务端慢于客户端超时（delayMs=2000 > 800ms） =="
printf '%-7s ' direct; call direct '{"sku":"SKU-1","quantity":1,"delayMs":2000}'

echo
echo "== 3. 服务端抛异常（sku=FAIL）：调用方只能超时，消息进死信 =="
printf '%-7s ' direct; call direct '{"sku":"FAIL","quantity":1}'

echo
echo "== 4. 20 个并发（观察线程阻塞是否成为瓶颈） =="
start=$(date +%s%N)
for i in $(seq 1 20); do
  curl -s --max-time 5 -o /dev/null -X POST "$BASE/api/quote?mode=direct" \
    -H 'Content-Type: application/json' -d '{"sku":"SKU-1","quantity":1}' &
done
wait
end=$(date +%s%N)
echo "20 并发总耗时 $(( (end-start)/1000000 )) ms"

echo
echo "== 5. 调用方按模式统计（毫秒） =="
curl -s "$BASE/api/stats"; echo

echo
echo "== 6. 被调方统计 =="
curl -s "$SERVER/server/stats"; echo

echo
echo "== 7. 队列现状（注意：没有 amq.rabbitmq.reply-to） =="
docker exec rabbitmq-rpc rabbitmqctl list_queues name messages consumers 2>/dev/null || \
  echo "(跳过：没有可用的 docker exec)"
