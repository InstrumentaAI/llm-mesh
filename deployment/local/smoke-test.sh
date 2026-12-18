#!/usr/bin/env bash
# Local testing only: sends real end-to-end chat requests through the gateway.
# It is run manually because it calls the configured provider and may incur cost.
set -Eeuo pipefail

repository_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
local_environment_file="${repository_root}/.env"

# Local testing only: load the API key copied when the control plane creates a client.
if [ -f "$local_environment_file" ]; then
  set -a
  # shellcheck source=/dev/null
  source "$local_environment_file"
  set +a
fi

minikube_profile="${MINIKUBE_PROFILE:-llm-mesh}"
gateway_node_port="${GATEWAY_NODE_PORT:-30080}"
catalog_model="local-openai/${OPENAI_MODEL:-}"

if ! command -v curl >/dev/null 2>&1; then
  echo "Required command is not installed: curl" >&2
  exit 1
fi

for variable in OPENAI_MODEL LLM_MESH_CLIENT_API_KEY; do
  if [ -z "${!variable:-}" ]; then
    echo "$variable must be set" >&2
    exit 1
  fi
done

if [ -z "${GATEWAY_URL:-}" ]; then
  if ! command -v minikube >/dev/null 2>&1; then
    echo "Required command is not installed: minikube" >&2
    exit 1
  fi
  gateway_url="http://$(minikube ip --profile "$minikube_profile"):${gateway_node_port}"
else
  gateway_url="${GATEWAY_URL%/}"
fi

echo "Sending one chat completion request to ${gateway_url}"
curl --fail-with-body \
  --header "Authorization: Bearer ${LLM_MESH_CLIENT_API_KEY}" \
  --header 'Content-Type: application/json' \
  --data "{\"model\":\"${catalog_model}\",\"messages\":[{\"role\":\"user\",\"content\":\"Reply with exactly one word: how are you ?\"}]}" \
  "${gateway_url}/v1/chat/completions"
printf '\n'

echo "Sending one streaming chat completion request to ${gateway_url}"
curl --fail-with-body \
  --no-buffer \
  --header "Authorization: Bearer ${LLM_MESH_CLIENT_API_KEY}" \
  --header 'Content-Type: application/json' \
  --header 'Accept: text/event-stream' \
  --data "{\"model\":\"${catalog_model}\",\"stream\":true,\"messages\":[{\"role\":\"user\",\"content\":\"Reply with exactly two words: how are you?\"}]}" \
  "${gateway_url}/v1/chat/completions"
printf '\n'
