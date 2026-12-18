# syntax=docker/dockerfile:1

FROM rust:1.97.1-bookworm AS builder

RUN cargo install sqlx-cli \
    --version 0.8.6 \
    --no-default-features \
    --features rustls,postgres \
    --locked

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 1001 migrations \
    && useradd --system --uid 1001 --gid migrations --no-create-home --home-dir /nonexistent migrations

COPY --from=builder /usr/local/cargo/bin/sqlx /usr/local/bin/sqlx
COPY migrations /migrations

USER 1001:1001

ENTRYPOINT ["sqlx", "migrate", "run", "--source", "/migrations"]
