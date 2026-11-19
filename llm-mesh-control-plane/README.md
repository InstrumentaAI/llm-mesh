# LLM Mesh Control Plane

The control plane is the administrative interface for managing LLM Mesh configuration. It is a separate TypeScript application that writes configuration to PostgreSQL. The Rust gateway remains the data plane and consumes that configuration.

## Development

Create `.env.local` with the PostgreSQL connection string:

```sh
DATABASE_URL=postgres://llm_mesh:llm_mesh@localhost:5432/llm_mesh
```

Install dependencies and start the development server:

```sh
pnpm install
pnpm dev
```

Open `http://localhost:3000`. The health endpoint is available at `GET /api/health`.

## Boundaries

- UI pages and API route handlers use the same server services.
- Only server-side modules connect to PostgreSQL.
- PostgreSQL migrations remain under `../database/postgres/migrations`.
- The control plane does not import gateway implementation code.
