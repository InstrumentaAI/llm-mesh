# LLM Mesh Control Plane

The control plane is the administrative interface for managing LLM Mesh configuration. It is a separate TypeScript application that writes configuration to PostgreSQL. The Rust gateway remains the data plane and consumes that configuration.

## Local testing

The current control-plane UI requires Node.js 20.9 or newer and pnpm 11.x.
Install Node.js using the installer or version manager documented on the
[official Node.js download page](https://nodejs.org/en/download), then verify the installation:

```sh
node --version
```

Install dependencies and start the development server:

```sh
pnpm install
pnpm dev
```

Open `http://localhost:3000`. The health endpoint is available at `GET /api/health`.

Database-backed functionality will require `.env.local` with the PostgreSQL connection string:

```sh
DATABASE_URL=postgres://llm_mesh:llm_mesh@localhost:5432/llm_mesh
AUTH_SECRET=replace-with-a-random-secret
AUTH_TRUST_HOST=true
AUTH_OIDC_ISSUER=https://identity.example.com
AUTH_OIDC_CLIENT_ID=llm-mesh-control-plane
AUTH_OIDC_CLIENT_SECRET=replace-with-the-oidc-client-secret
CONTROL_PLANE_AUTHORIZED_EMAILS=admin@example.com,developer@example.com
```

Register `http://localhost:3000/api/auth/callback/oidc` as the local callback URL with the
OIDC provider. `CONTROL_PLANE_AUTHORIZED_EMAILS` is a comma-separated allowlist used until
database-backed roles and permissions are introduced. Authentication fails closed when any
required authentication setting is missing.

## Boundaries

- UI pages and API route handlers use the same server services.
- Only server-side modules connect to PostgreSQL.
- PostgreSQL migrations remain under `../database/postgres/migrations`.
- The control plane does not import gateway implementation code.
