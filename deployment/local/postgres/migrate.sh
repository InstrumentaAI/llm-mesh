#!/bin/sh

set -eu

if [ -z "${DATABASE_URL:-}" ]; then
    echo "DATABASE_URL must be set" >&2
    exit 1
fi

if ! command -v sqlx >/dev/null 2>&1; then
    echo "sqlx CLI is required; see database/postgres/README.md" >&2
    exit 1
fi

script_directory=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repository_root=$(CDPATH= cd -- "$script_directory/../../.." && pwd)
migrations_directory="$repository_root/database/postgres/migrations"

exec sqlx migrate run \
    --source "$migrations_directory" \
    --database-url "$DATABASE_URL"
