#!/usr/bin/env bash
# Local testing only: creates disposable provider and model configuration.
set -Eeuo pipefail

repository_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
compose_file="${repository_root}/compose.yaml"
postgres_database="${POSTGRES_DB:-llm_mesh}"
postgres_user="${POSTGRES_USER:-llm_mesh}"
postgres_password="${POSTGRES_PASSWORD:-llm_mesh_local}"

if [ -z "${OPENAI_MODEL:-}" ]; then
  echo "OPENAI_MODEL must be set" >&2
  exit 1
fi

docker compose --file "$compose_file" exec --no-TTY \
  --env "PGPASSWORD=$postgres_password" \
  postgres psql \
  --username "$postgres_user" \
  --dbname "$postgres_database" \
  --set ON_ERROR_STOP=1 \
  --set "openai_model=$OPENAI_MODEL" \
  --set "openai_base_url=${OPENAI_BASE_URL:-}" <<'SQL'
BEGIN;

INSERT INTO providers (
    id, name, provider_type, base_url, credential_reference, enabled
) VALUES (
    '00000000-0000-0000-0000-000000000002',
    'local-openai',
    'openai',
    NULLIF(:'openai_base_url', ''),
    'OPENAI_API_KEY',
    TRUE
)
ON CONFLICT (id) DO UPDATE SET
    base_url = EXCLUDED.base_url,
    enabled = EXCLUDED.enabled,
    updated_at = CURRENT_TIMESTAMP;

INSERT INTO models (
    id, provider_id, catalog_name, name, display_name, model_type, enabled,
    supports_streaming, supports_tools, supports_vision, currency
) VALUES (
    '00000000-0000-0000-0000-000000000003',
    '00000000-0000-0000-0000-000000000002',
    'local-openai/' || :'openai_model',
    :'openai_model',
    :'openai_model',
    'chat',
    TRUE,
    FALSE,
    FALSE,
    FALSE,
    'USD'
)
ON CONFLICT (id) DO UPDATE SET
    catalog_name = EXCLUDED.catalog_name,
    name = EXCLUDED.name,
    display_name = EXCLUDED.display_name,
    enabled = EXCLUDED.enabled,
    updated_at = CURRENT_TIMESTAMP;

COMMIT;
SQL

echo "Local PostgreSQL configuration is ready"
