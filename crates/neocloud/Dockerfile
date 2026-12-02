# syntax=docker/dockerfile:1.7
# The neocloud binary (console and app templates embedded), as a container. Build from the repository root:
#   docker build -f crates/neocloud/Dockerfile -t neocloud .

FROM oven/bun:1.4 AS console
WORKDIR /console
COPY crates/neocloud/console/package.json crates/neocloud/console/bun.lock* ./
RUN bun install
COPY crates/neocloud/console/ ./
RUN bun run build

# Toolchain pin: must match rust-toolchain.toml.
FROM rust:1.100.0-bookworm AS builder
WORKDIR /src
COPY . .
# the console was built in its own stage; build.rs embeds it as it is
COPY --from=console /console/dist crates/neocloud/console/dist
ENV NEOCLOUD_SKIP_CONSOLE_BUILD=1
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --profile release-neocloud --bin neocloud \
    && cp target/release-neocloud/neocloud /usr/local/bin/neocloud \
    && strip /usr/local/bin/neocloud

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --home /var/lib/neocloud neocloud \
    && mkdir -p /var/lib/neocloud/bundles && chown -R neocloud /var/lib/neocloud
COPY --from=builder /usr/local/bin/neocloud /usr/local/bin/neocloud
# in a container the node listens on every interface and keeps its state (and an embedded Postgres) in the volume
ENV NEOCLOUD_LISTEN=0.0.0.0:8080 \
    NEOCLOUD_DATA_DIR=/var/lib/neocloud \
    NEOCLOUD_POSTGRES_DIR=/var/lib/neocloud/postgres-server
USER neocloud
EXPOSE 8080
ENTRYPOINT ["neocloud"]
CMD ["serve"]
