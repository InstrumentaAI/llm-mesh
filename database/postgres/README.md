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
./scripts/postgres/migrate.sh
```

Run the same command again to confirm there are no pending migrations.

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
