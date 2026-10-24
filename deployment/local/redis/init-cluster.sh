#!/bin/sh
# Forms the local Redis Cluster: redis-primary owns every slot and redis-replica
# replicates it. Each step is skipped when already done, so reruns are safe.
set -eu

primary_host=redis-primary
primary_port=7002
replica_host=redis-replica
replica_port=7001

# Nodes announce host.minikube.internal so the gateway inside Minikube can reach
# them. CLUSTER MEET accepts only an IP address, so the name is resolved here.
announce_host=host.minikube.internal
replica_announce_port=7001
replica_announce_bus_port=17001

fail() {
  echo "Redis Cluster initialization failed: $*" >&2
  echo "If the nodes hold state from an earlier run, reset them with ./gateway-down" >&2
  exit 1
}

# redis-cli exits 0 when the server replies with an error, so the reply is checked.
redis() {
  host=$1
  port=$2
  shift 2
  reply="$(redis-cli -h "$host" -p "$port" "$@")" || fail "cannot reach ${host}:${port}"
  case "$reply" in
    ERR* | "(error)"*) fail "${host}:${port} $*: ${reply}" ;;
  esac
  printf '%s\n' "$reply"
}

cluster_info_field() {
  redis "$1" "$2" CLUSTER INFO | tr -d '\r' | sed -n "s/^$3://p"
}

wait_until() {
  description=$1
  shift
  attempts=0
  until "$@"; do
    attempts=$((attempts + 1))
    if [ "$attempts" -ge 30 ]; then
      fail "timed out waiting for ${description}"
    fi
    sleep 1
  done
}

primary_id="$(redis "$primary_host" "$primary_port" CLUSTER MYID)"
replica_id="$(redis "$replica_host" "$replica_port" CLUSTER MYID)"

primary_knows_replica() {
  redis "$primary_host" "$primary_port" CLUSTER NODES | grep -q "^${replica_id} "
}

replica_knows_primary() {
  redis "$replica_host" "$replica_port" CLUSTER NODES | grep -q "^${primary_id} "
}

replica_follows_primary() {
  redis "$replica_host" "$replica_port" CLUSTER NODES | grep -q " myself,slave ${primary_id} "
}

replication_link_up() {
  redis "$replica_host" "$replica_port" INFO replication | grep -q "^master_link_status:up"
}

cluster_ok() {
  [ "$(cluster_info_field "$primary_host" "$primary_port" cluster_state)" = ok ] &&
    [ "$(cluster_info_field "$replica_host" "$replica_port" cluster_state)" = ok ]
}

if ! primary_knows_replica; then
  announce_ip="$(getent hosts "$announce_host" | awk '{ print $1; exit }')"
  if [ -z "$announce_ip" ]; then
    fail "cannot resolve ${announce_host}"
  fi
  redis "$primary_host" "$primary_port" \
    CLUSTER MEET "$announce_ip" "$replica_announce_port" "$replica_announce_bus_port" >/dev/null
fi

if [ "$(cluster_info_field "$primary_host" "$primary_port" cluster_slots_assigned)" = 0 ]; then
  redis "$primary_host" "$primary_port" CLUSTER ADDSLOTSRANGE 0 16383 >/dev/null
fi

if ! replica_follows_primary; then
  wait_until "the replica to learn about the primary" replica_knows_primary
  redis "$replica_host" "$replica_port" CLUSTER REPLICATE "$primary_id" >/dev/null
fi

wait_until "replication from the primary" replication_link_up
wait_until "both nodes to report cluster_state:ok" cluster_ok

echo "Redis Cluster is ready with one primary and one replica"
