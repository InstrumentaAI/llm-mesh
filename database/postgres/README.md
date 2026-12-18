# PostgreSQL migrations

PostgreSQL schema changes live in [`migrations`](./migrations) and are applied
with SQLx. SQLx records applied versions and checksums in the
`_sqlx_migrations` table, so rerunning the migration command is safe.

## Install the migration CLI

Install the same SQLx version used by the gateway:

```sh
cargo install sqlx-cli \
  --version 0.8.6 \
  --no-default-features \
  --features rustls,postgres \
  --locked
```

## Run locally

Start PostgreSQL and wait for it to become healthy:

```sh
docker compose up -d --wait postgres
```

Set the connection URL and apply all pending migrations:

```sh
export DATABASE_URL='postgres://llm_mesh:llm_mesh_local@localhost:5432/llm_mesh'
./deployment/local/postgres/migrate.sh
```

Run the same command again to confirm there are no pending migrations.

The repository's `./gateway-up` helper runs this migration step automatically
using the local Compose PostgreSQL settings. Set `DATABASE_URL` to override its
generated local connection URL.

`./gateway-up` does not insert application configuration. For local testing, create providers,
models, gateway clients, permissions, quotas, and rate limits through the control plane. A client's
plaintext API key is displayed once; only its SHA-256 hash is stored in PostgreSQL. Provider
credentials are supplied separately through deployment environment variables and are not stored in
PostgreSQL.

After startup, make one real provider request with:

```bash
LLM_MESH_MODEL='<provider-name>/<model-name>' \
LLM_MESH_CLIENT_API_KEY='<copied-control-plane-api-key>' \
./deployment/local/smoke-test.sh
```

Set `GATEWAY_URL` if the Minikube node IP is not directly reachable from the
host.

## Add a migration

Create migrations from the repository root, using a timestamped version and a
short description:

```sh
sqlx migrate add \
  --source database/postgres/migrations \
  <description>
```

Once a migration has been applied to a shared environment, do not edit it.
Create a new migration for subsequent schema changes instead.

Deployments should run migrations as a separate one-shot step before starting
or updating gateway instances. The gateway does not own schema migration
execution.

## Run as a deployment Job

The migration image contains SQLx CLI `0.8.6` and the migrations from this directory:

```sh
docker build \
  --tag llm-mesh-postgres-migrations:0.1.0 \
  ./database/postgres
```

The standalone Helm chart runs this image as a pre-install/pre-upgrade Job and reads
`DATABASE_URL` from an existing Kubernetes Secret. See the
[deployment guide](../../docs/deployment.md#apply-postgresql-migrations) for the complete command
and deployment order.
