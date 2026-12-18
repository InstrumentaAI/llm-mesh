# LLM Mesh Control Plane

The control plane is the administrative application for LLM Mesh. It authenticates individual
people through OIDC and writes validated gateway configuration to PostgreSQL. The Rust gateway is a
separate data plane that consumes that configuration.

## Current capabilities

- OIDC login with verified-email allowlisting
- Administrator, developer, and viewer roles
- Provider and model catalog management
- Gateway client creation and one-time API-key display
- Developer assignment to gateway clients
- Client-model permissions
- Client-wide token quotas and request-rate limits
- Overview of configured resources

Control-plane users represent people. Gateway clients represent applications or teams and use
separate API keys when calling the gateway.

## Roles

- `admin`: the single global administrator; creates and updates providers, models, gateway clients,
  and developer assignments.
- `developer`: updates model permissions and client-wide limits for assigned gateway clients.
- `viewer`: can view configuration but cannot alter resources.

Every authorized identity may view providers, models, and clients. At most one active identity can
hold the global administrator role.

## Local testing

To run the complete LLM Mesh environment, use `./gateway-up` from the repository root. It builds
and deploys both the gateway and control plane to Minikube. The root
[local testing guide](../README.md#local-testing) describes the required OIDC settings and how to
create a gateway client for the smoke test.

The steps below run only the control plane in development mode.

Use Node.js 24 and pnpm `11.25.0`, matching CI.

```sh
node --version
corepack enable
corepack prepare pnpm@11.25.0 --activate
pnpm --version
```

Start PostgreSQL and apply the shared schema from the repository root:

```sh
docker compose up -d --wait postgres
export DATABASE_URL='postgres://llm_mesh:llm_mesh_local@localhost:5432/llm_mesh'
./deployment/local/postgres/migrate.sh
```

Create `llm-mesh-control-plane/.env.local`:

```sh
DATABASE_URL=postgres://llm_mesh:llm_mesh_local@localhost:5432/llm_mesh
AUTH_SECRET=<random-session-secret>
AUTH_TRUST_HOST=true
AUTH_OIDC_ISSUER=http://localhost:8180/realms/llm-mesh
AUTH_OIDC_CLIENT_ID=llm-mesh-control-plane
AUTH_OIDC_CLIENT_SECRET=<oidc-client-secret>
CONTROL_PLANE_AUTHORIZED_EMAILS=admin@example.com,developer@example.com
CONTROL_PLANE_BOOTSTRAP_ADMIN_EMAILS=admin@example.com
```

Generate `AUTH_SECRET` with:

```sh
openssl rand -base64 32
```

`AUTH_SECRET` protects control-plane sessions. It is unrelated to gateway API keys, which the
control plane generates and displays once when an administrator creates a gateway client.

Register this callback with the local OIDC provider:

```text
http://localhost:3000/api/auth/callback/oidc
```

Install dependencies and start the application:

```sh
cd llm-mesh-control-plane
pnpm install --frozen-lockfile
pnpm dev
```

Open `http://localhost:3000`.

`CONTROL_PLANE_AUTHORIZED_EMAILS` controls which verified OIDC identities may sign in. On first
sign-in, an authorized user is created with the `viewer` role unless their email appears in
`CONTROL_PLANE_BOOTSTRAP_ADMIN_EMAILS`. Bootstrap administrators must also be authorized. Remove
the bootstrap setting after the initial administrator signs in; existing database roles are never
overwritten by environment values.

Do not commit `.env.local`. It is ignored by Git.

## Health endpoints

| Path | Purpose |
| --- | --- |
| `/api/health` | Process liveness |
| `/api/ready` | Required authentication configuration and PostgreSQL readiness |

Both endpoints are public so Kubernetes can probe them without an OIDC session.

## Development checks

```sh
pnpm typecheck
pnpm build
```

## Deployment

The control plane has a standalone-output Dockerfile and a Helm chart under
[`charts/llm-mesh-control-plane`](../charts/llm-mesh-control-plane). Apply PostgreSQL migrations
before installing or upgrading it.

See the [deployment guide](../docs/deployment.md) for the image build, runtime Secret, OIDC
callback, migration Job, and Helm commands.

## Boundaries

- UI pages and API handlers use the same server-side services.
- Browser code never connects directly to PostgreSQL.
- The control plane and gateway share only the PostgreSQL schema, not implementation modules.
- Provider secret values are deployment environment variables; PostgreSQL stores only credential
  reference names.
- Durable usage analytics and audit history are not yet available.
