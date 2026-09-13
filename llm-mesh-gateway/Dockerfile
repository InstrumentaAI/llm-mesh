# syntax=docker/dockerfile:1

FROM rust:1.97.1-bookworm AS builder

WORKDIR /build

COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY src ./src

RUN cargo build --locked --release


FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system gateway \
    && useradd --system --gid gateway --no-create-home --home-dir /nonexistent gateway

COPY --from=builder /build/target/release/llm-mesh-gateway /usr/local/bin/llm-mesh-gateway

USER gateway:gateway

EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/llm-mesh-gateway"]
