# Deployment guide

LLM Mesh provides Dockerfiles and Helm charts. It does not publish container images; build the
images and make them available to your Kubernetes cluster through your own registry or local image
loader.

## Prerequisites

- Docker or another compatible image builder
- Kubernetes
- Helm 3
- `kubectl`
- PostgreSQL 17-compatible service
- Redis Cluster
- An OIDC provider for control-plane login
- Provider credentials, currently an OpenAI API key or compatible endpoint credential

PostgreSQL and Redis are external runtime dependencies. The production charts do not install
them.

## Build the images

From the repository root:

```sh
docker build \
  --tag llm-mesh-gateway:0.1.0 \
  ./llm-mesh-gateway

docker build \
  --tag llm-mesh-control-plane:0.1.0 \
  ./llm-mesh-control-plane

docker build \
  --tag llm-mesh-postgres-migrations:0.1.0 \
  ./database/postgres
```

Load or push these images using the mechanism supported by your cluster. In production, prefer an
immutable image digest over a mutable tag; each chart supports `image.digest`.

## Create the namespace and Secrets

```sh
kubectl create namespace llm-mesh
```

Create a Secret used only by the migration Job:

```sh
kubectl create secret generic llm-mesh-database \
  --namespace llm-mesh \
  --from-literal=DATABASE_URL='<postgres-connection-url>'
```

Create the gateway runtime Secret. It must contain `DATABASE_URL` and every environment variable
referenced by an enabled provider row:

```sh
kubectl create secret generic llm-mesh-gateway-runtime \
  --namespace llm-mesh \
  --from-literal=DATABASE_URL='<postgres-connection-url>' \
  --from-literal=OPENAI_API_KEY='<provider-api-key>'
```

Create the control-plane runtime Secret:

```sh
kubectl create secret generic llm-mesh-control-plane-runtime \
  --namespace llm-mesh \
  --from-literal=DATABASE_URL='<postgres-connection-url>' \
  --from-literal=AUTH_SECRET='<random-session-secret>' \
  --from-literal=AUTH_OIDC_ISSUER='<oidc-issuer-url>' \
  --from-literal=AUTH_OIDC_CLIENT_ID='<oidc-client-id>' \
  --from-literal=AUTH_OIDC_CLIENT_SECRET='<oidc-client-secret>' \
  --from-literal=CONTROL_PLANE_AUTHORIZED_EMAILS='<comma-separated-emails>' \
  --from-literal=CONTROL_PLANE_BOOTSTRAP_ADMIN_EMAILS='<initial-admin-email>'
```

`CONTROL_PLANE_BOOTSTRAP_ADMIN_EMAILS` is optional. Remove it after the first administrator has
signed in. Never commit Secret values or production values containing credentials.

## Apply PostgreSQL migrations

Run migrations before installing or upgrading either application:

```sh
helm upgrade --install llm-mesh-postgres-migrations \
  ./charts/llm-mesh-postgres-migrations \
  --namespace llm-mesh \
  --set image.repository=llm-mesh-postgres-migrations \
  --set image.tag=0.1.0 \
  --set databaseSecret.name=llm-mesh-database \
  --wait
```

The chart runs a pre-install/pre-upgrade SQLx Job. A failed migration fails the Helm operation.
SQLx records migration versions and checksums in `_sqlx_migrations`, so rerunning the same image is
safe. Never edit a migration that has been applied to a shared environment.

## Install the control plane

Create a values file such as `control-plane-values.yaml`:

```yaml
image:
  repository: llm-mesh-control-plane
  tag: 0.1.0

runtimeSecret:
  name: llm-mesh-control-plane-runtime
```

Install it:

```sh
helm upgrade --install llm-mesh-control-plane \
  ./charts/llm-mesh-control-plane \
  --namespace llm-mesh \
  --values control-plane-values.yaml \
  --wait
```

The chart creates an internal `ClusterIP` Service. Configure ingress and TLS using your platform's
standard tooling. Register this callback with the OIDC provider:

```text
https://<control-plane-host>/api/auth/callback/oidc
```

For a temporary local connection:

```sh
kubectl port-forward \
  --namespace llm-mesh \
  service/llm-mesh-control-plane \
  3000:80
```

## Install the gateway

Create `gateway-values.yaml`:

```yaml
image:
  repository: llm-mesh-gateway
  tag: 0.1.0

runtimeSecret:
  name: llm-mesh-gateway-runtime

redis:
  clusterNodes: redis://redis-cluster:6379
```

Install it:

```sh
helm upgrade --install llm-mesh-gateway \
  ./charts/llm-mesh-gateway \
  --namespace llm-mesh \
  --values gateway-values.yaml \
  --wait
```

The gateway starts listening before it becomes ready. Kubernetes sends traffic only after the
initial configuration snapshots are published and Redis is reachable.

## Configure the gateway

Use the control plane to create, in order:

1. A provider with a unique name and credential-reference environment variable.
2. One or more models attached to that provider.
3. A gateway client.
4. Client-model permissions.
5. Optional client-wide token quota and request-rate policies.

Provider credentials must already exist in the gateway runtime Secret. Adding a new credential
reference requires updating the Secret and running a Helm upgrade so the checksum annotation
rolls the gateway pods.

## Upgrade order

For every release:

1. Build the new migration and application images.
2. Run the migration Helm release and wait for success.
3. Upgrade the control plane.
4. Upgrade the gateway.
5. Confirm readiness and make a real request through the gateway.

Database migrations are forward-only. Rolling application binaries back does not roll the schema
back; migrations must remain compatible with the application versions used during a rollout.

## Health checks

| Component | Liveness | Readiness |
| --- | --- | --- |
| Gateway | `/health` | `/ready` |
| Control plane | `/api/health` | `/api/ready` |

The charts configure these probes and restart workloads when their ConfigMap or referenced runtime
Secret changes.

## Deployment CI

[`deployment-build.yml`](../.github/workflows/deployment-build.yml) validates deployment changes by:

- building gateway and control-plane images without publishing them;
- building and executing the migration image against PostgreSQL 17;
- applying migrations twice to confirm repeatability;
- linting, rendering, and packaging all Helm charts.

The workflow validates artifacts; it does not publish images or deploy to a cluster.

## Production responsibilities

The repository does not currently provide ingress, TLS certificates, managed PostgreSQL, managed
Redis, backups, external Secret integration, autoscaling, or a full deployment E2E environment.
Operators should supply these using their infrastructure platform.
