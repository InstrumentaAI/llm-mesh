# Local prerequisites

The complete local environment uses Docker for PostgreSQL, Redis, and Keycloak, and Minikube for
the gateway and control plane. The repository-root `gateway-up` and `gateway-down` scripts require
a Bash environment.

Windows users should follow the [Windows WSL2 setup](./windows-wsl-setup.md). Native PowerShell and
Command Prompt are not supported by the local scripts.

## Required tools

Install the following tools before running `./gateway-up`:

| Tool | Purpose |
| --- | --- |
| Docker with Compose | Runs PostgreSQL, Redis, Keycloak, and builds application images |
| Minikube | Runs the local Kubernetes cluster |
| Helm | Installs the gateway and control-plane charts |
| kubectl | Manages and exposes the local workloads |
| Rust and Cargo | Installs SQLx CLI |
| SQLx CLI `0.8.6` | Applies the PostgreSQL migrations |
| curl | Runs the smoke test and downloads local tooling |

Use the official installation instructions for
[Docker Desktop](https://docs.docker.com/desktop/),
[Minikube](https://minikube.sigs.k8s.io/docs/start/),
[Helm](https://helm.sh/docs/intro/install/),
[kubectl](https://kubernetes.io/docs/tasks/tools/), and
[Rust](https://www.rust-lang.org/tools/install).

Install the SQLx CLI after Rust is available:

```sh
cargo install sqlx-cli \
  --version 0.8.6 \
  --no-default-features \
  --features rustls,postgres \
  --locked
```

Verify the installation:

```sh
docker version
docker compose version
minikube version
helm version
kubectl version --client
cargo --version
sqlx --version
curl --version
```

Docker must be running before `./gateway-up` is executed.

## Local Keycloak

LLM Mesh does not deploy an identity provider. For local testing, run Keycloak separately in
Docker. The following credentials are intentionally simple and must never be used outside local
development.

```sh
docker run --name llm-mesh-keycloak \
  --detach \
  --publish 8180:8080 \
  --env KC_BOOTSTRAP_ADMIN_USERNAME=admin \
  --env KC_BOOTSTRAP_ADMIN_PASSWORD=admin \
  quay.io/keycloak/keycloak:26.8.4 start-dev
```

The same issuer hostname must reach this Keycloak instance from both the browser and the Minikube
pods. The local scripts already make `host.minikube.internal` resolve to the host from Minikube.
Make that name resolve to `127.0.0.1` on the computer running the browser as well.

On macOS or Linux, add this entry to `/etc/hosts` if the name does not already resolve:

```text
127.0.0.1 host.minikube.internal
```

On Windows, open `C:\Windows\System32\drivers\etc\hosts` as an administrator and add the same
entry. This change belongs to Windows, not the WSL `/etc/hosts` file, because the browser runs on
Windows.

Open `http://host.minikube.internal:8180/admin` and sign in with `admin` / `admin`. Then:

1. Create a realm named `llm-mesh`.
2. Create an OpenID Connect client named `llm-mesh-control-plane`.
3. Enable client authentication and the standard authorization-code flow.
4. Add the callback URL used to expose the control plane. For a stable local port-forward, use
   `http://localhost:3000/api/auth/callback/oidc`.
5. Add `http://localhost:3000` as an allowed web origin.
6. Copy the generated client secret from the client's credentials page.
7. Create `admin@example.com`, mark its email as verified, and set a non-temporary password.

Create the repository-root `.env` file:

```sh
AUTH_URL='http://localhost:3000'
AUTH_OIDC_ISSUER='http://host.minikube.internal:8180/realms/llm-mesh'
AUTH_OIDC_CLIENT_ID='llm-mesh-control-plane'
AUTH_OIDC_CLIENT_SECRET='<keycloak-client-secret>'
CONTROL_PLANE_AUTHORIZED_EMAILS='admin@example.com'
CONTROL_PLANE_BOOTSTRAP_ADMIN_EMAILS='admin@example.com'

# Optional until an OpenAI provider references this variable.
OPENAI_API_KEY='<provider-api-key>'
```

`AUTH_URL` is the browser-facing control-plane URL. `AUTH_OIDC_ISSUER` is the Keycloak URL that
the control-plane pod uses for OIDC discovery; these values serve different purposes.

After the first administrator signs in, remove `CONTROL_PLANE_BOOTSTRAP_ADMIN_EMAILS` and rerun
`./gateway-up`. The administrator role is stored in PostgreSQL and does not depend on the bootstrap
setting afterward.

Start the stack:

```sh
./gateway-up
```

For a stable callback URL, expose the control plane from another terminal:

```sh
kubectl --context llm-mesh \
  --namespace llm-mesh \
  port-forward service/llm-mesh-control-plane 3000:80
```

Open `http://localhost:3000` and sign in through Keycloak.

Keycloak's `start-dev` command is for local development only. Production deployments must use a
properly configured and secured OIDC provider.

## Troubleshooting

- If `gateway-up` reports that a command is missing, install it in the same Bash environment from
  which the script is running.
- If OIDC redirects fail, confirm that `AUTH_OIDC_ISSUER` opens from the browser and from a pod in
  Minikube, and that the exact callback URL is registered in Keycloak.
- If port `5432` is already in use, add `POSTGRES_PORT=5433` to the repository-root `.env` file.
- If a Docker credential or OIDC setting changes, rerun `./gateway-up` so the Kubernetes Secrets
  and pods are refreshed.

## Official references

- [Keycloak Docker getting started](https://www.keycloak.org/getting-started/getting-started-docker)
- [Docker Desktop documentation](https://docs.docker.com/desktop/)
- [Minikube start guide](https://minikube.sigs.k8s.io/docs/start/)
- [Install kubectl](https://kubernetes.io/docs/tasks/tools/)
