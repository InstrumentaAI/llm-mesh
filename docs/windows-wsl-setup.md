# Windows setup with WSL2

LLM Mesh supports local Windows development through WSL2 with Ubuntu. Run repository commands,
including `gateway-up` and `gateway-down`, from the Ubuntu terminal. Native PowerShell and Command
Prompt are not supported by these Bash scripts.

## 1. Install WSL2 and Ubuntu

Open PowerShell as an administrator:

```powershell
wsl --install -d Ubuntu
```

Restart Windows when prompted, open Ubuntu, and create the Linux user requested during first
startup. Then update WSL from PowerShell:

```powershell
wsl --update
wsl --list --verbose
```

The Ubuntu distribution must report version `2`. If it does not, run:

```powershell
wsl --set-version Ubuntu 2
```

## 2. Install Docker Desktop

Install [Docker Desktop for Windows](https://docs.docker.com/desktop/setup/install/windows-install/).
In Docker Desktop:

1. Enable **Use the WSL 2 based engine**.
2. Open **Settings > Resources > WSL Integration**.
3. Enable integration for Ubuntu.
4. Use Linux containers.

Do not install a second Docker Engine inside Ubuntu. Docker Desktop supplies the Docker CLI and
engine integration to WSL.

Restart the Ubuntu terminal and verify:

```sh
docker version
docker compose version
```

## 3. Install Linux packages

Run inside Ubuntu:

```sh
sudo apt update
sudo apt install -y build-essential ca-certificates curl git libssl-dev pkg-config
```

## 4. Install kubectl, Minikube, and Helm

The following commands support the `amd64` and `arm64` Ubuntu architectures used by WSL:

```sh
architecture="$(dpkg --print-architecture)"

kubectl_version="$(curl -L -s https://dl.k8s.io/release/stable.txt)"
curl -LO "https://dl.k8s.io/release/${kubectl_version}/bin/linux/${architecture}/kubectl"
sudo install -o root -g root -m 0755 kubectl /usr/local/bin/kubectl
rm kubectl

curl -LO "https://storage.googleapis.com/minikube/releases/latest/minikube_latest_${architecture}.deb"
sudo dpkg -i "minikube_latest_${architecture}.deb"
rm "minikube_latest_${architecture}.deb"

curl -fsSL https://raw.githubusercontent.com/helm/helm/main/scripts/get-helm-3 | bash
```

Verify the tools:

```sh
kubectl version --client
minikube version
helm version
```

## 5. Install Rust and SQLx

Install Rust inside Ubuntu:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

Install the SQLx CLI version used by the repository:

```sh
cargo install sqlx-cli \
  --version 0.8.6 \
  --no-default-features \
  --features rustls,postgres \
  --locked
```

Verify both commands:

```sh
cargo --version
sqlx --version
```

## 6. Clone the repository inside WSL

Keep the repository in the WSL Linux filesystem instead of `/mnt/c`. Linux tools and Docker bind
mounts perform better there.

```sh
mkdir -p "$HOME/src"
cd "$HOME/src"
git clone https://github.com/InstrumentaAI/llm-mesh.git
cd llm-mesh
```

If the repository already exists only on Windows, clone it again inside WSL rather than running
the local scripts against the Windows-mounted copy.

## 7. Configure Keycloak

Follow the [local prerequisites and Keycloak guide](./local-prerequisites.md#local-keycloak).
Because the login browser runs on Windows, add the following entry to the Windows hosts file at
`C:\Windows\System32\drivers\etc\hosts`:

```text
127.0.0.1 host.minikube.internal
```

Create the repository-root `.env` file described in that guide. Keep it inside the WSL repository;
it is ignored by Git. Keep `AUTH_URL=http://localhost:3000`; it is the browser-facing callback
address, while `AUTH_OIDC_ISSUER` points to Keycloak through `host.minikube.internal`.

## 8. Start LLM Mesh

From the repository root in Ubuntu:

```sh
./gateway-up
```

Expose the control plane on a stable URL from a second Ubuntu terminal:

```sh
kubectl --context llm-mesh \
  --namespace llm-mesh \
  port-forward service/llm-mesh-control-plane 3000:80
```

Open `http://localhost:3000` in the Windows browser. WSL forwards the port to Windows. If Windows
cannot connect, run `wsl --shutdown` from PowerShell, reopen Docker Desktop and Ubuntu, and restart
the stack and port-forward.

Use the control plane to create the provider, model, gateway client, model permissions, quota, and
rate-limit configuration. Then follow the root [local testing guide](../README.md#local-testing)
to run the smoke test.

Stop the environment from Ubuntu:

```sh
./gateway-down
```

## Official references

- [Install WSL](https://learn.microsoft.com/windows/wsl/install)
- [Docker Desktop WSL2 backend](https://docs.docker.com/desktop/features/wsl/)
- [Work across Windows and Linux file systems](https://learn.microsoft.com/windows/wsl/filesystems)
- [Install kubectl on Linux](https://kubernetes.io/docs/tasks/tools/install-kubectl-linux/)
- [Install Minikube](https://minikube.sigs.k8s.io/docs/start/)
