#!/usr/bin/env bash
# 一键跑 kafka-rpc-demo 的冒烟：三种模式各调一遍 + 延迟基准 + 失败语义 + Topic/消费组现状
# 需要 broker（study-stack kafka）+ kafka-server(8091) + kafka-client(8090) 都在跑
# 用法：bash scripts/smoke.sh          （或 ROUNDS=50 BASE=... 改参数）
set -u
BASE=${BASE:-http://127.0.0.1:8090}
SERVER=${SERVER:-http://127.0.0.1:8091}
ROUNDS=${ROUNDS:-30}
MODES=${MODES:-"replying shared raw"}
FAIL_MODE=${FAIL_MODE:-replying}

call() { # call <mode> <body>
  printf '%-10s ' "$1"
  curl -s --max-time 8 -X POST "$BASE/api/quote?mode=$1" -H 'Content-Type: application/json' -d "$2" | cut -c1-200
  echo
}

echo "== 0. 环境 =="
curl -s "$BASE/api/info"; echo
curl -s "$SERVER/server/stats"; echo

echo
echo "== 1. 各模式调用一遍 =="
call "$FAIL_MODE" '{"sku":"SKU-1","quantity":1}'
for m in $MODES; do call "$m" '{"sku":"SKU-1","quantity":1}'; done

echo
echo "== 2. 各模式 ${ROUNDS} 次顺序调用 =="
for m in $MODES; do
  printf '%-10s ' "$m"
  start=$(date +%s%N)
  for i in $(seq 1 "$ROUNDS"); do
    curl -s --max-time 5 -o /dev/null -X POST "$BASE/api/quote?mode=$m" \
      -H 'Content-Type: application/json' -d '{"sku":"SKU-1","quantity":1}'
  done
  end=$(date +%s%N)
  echo "平均 $(( (end - start) / ROUNDS / 1000000 )) ms/次（含每轮 curl 进程启动开销，精确数字看 /api/stats 的应用内统计）"
done

echo
echo "== 3. 超时（服务端慢 2s > 800ms）：调用方 504，但服务端已处理 =="
call "$FAIL_MODE" '{"sku":"SKU-1","quantity":1,"delayMs":2000}'

echo
echo "== 4. 服务端抛异常（sku=FAIL）：调用方只能超时 =="
call "$FAIL_MODE" '{"sku":"FAIL","quantity":1}'

echo
echo "== 5. 服务端视角（FAIL 其实收到并重试过） =="
curl -s "$SERVER/server/stats"; echo

echo
echo "== 6. 统计与 Topic =="
curl -s "$BASE/api/stats"; echo
MSYS_NO_PATHCONV=1 docker exec kafka /opt/kafka/bin/kafka-topics.sh --bootstrap-server localhost:9092 --list 2>/dev/null | grep '^rpc\.' || true
