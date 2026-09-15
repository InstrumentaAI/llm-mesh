#!/bin/sh
set -eu

primary_id="$(redis-cli -h redis-primary -p 7000 CLUSTER MYID)"

redis-cli -h redis-primary -p 7000 \
  CLUSTER MEET host.minikube.internal 7001

sleep 2

redis-cli -h redis-primary -p 7000 \
  CLUSTER ADDSLOTSRANGE 0 16383

redis-cli -h redis-replica -p 7001 \
  CLUSTER REPLICATE "$primary_id"

echo "Redis Cluster is ready with one primary and one replica"
