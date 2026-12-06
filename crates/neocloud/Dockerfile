# syntax=docker/dockerfile:1.7
# The neocloud binary (console and app templates embedded), as a container. Build from the repository root:
#   docker build -f crates/neocloud/Dockerfile -t neocloud .
#
# One node with an embedded Postgres (state in the /var/lib/neocloud volume):
#   docker run -d -p 8080:8080 -v neocloud-data:/var/lib/neocloud -e NEOCLOUD_API_TOKEN=... -e NEOCLOUD_CLUSTER_KEY=... neocloud
# A fleet: every node gets the same NEOCLOUD_DATABASE_URL and NEOCLOUD_CLUSTER_KEY (see compose.yaml).
# Configuration is the NEOCLOUD_* environment (every flag of `neocloud serve` reads one).
#
# Native modules for apps (operator-installed): mount them at /opt/neocloud/native. Nothing looks there by itself;
# the loader follows Lua 5.1 section 5.3, so set LUA_CPATH, e.g. -e 'LUA_CPATH=/opt/neocloud/native/?.so;;'.

ARG VERSION=dev
ARG REVISION=unknown

FROM --platform=$BUILDPLATFORM oven/bun:1.4 AS console
WORKDIR /console
COPY crates/neocloud/console/package.json crates/neocloud/console/bun.lock ./
RUN bun install --frozen-lockfile
COPY crates/neocloud/console/ ./
RUN bun run build

# Toolchain pin: must match rust-toolchain.toml.
FROM rust:1.100.0-bookworm AS builder
ARG NEOCLOUD_BUILD_FEATURES=""
ARG NEOCLOUD_BUNDLED_POSTGRES_VERSION=""
ARG NEOCLOUD_BUNDLED_POSTGRES_SHA256=""
# Seed the dependency's archive cache when a reproducible bundled build pins a release.
RUN if [ -n "$NEOCLOUD_BUNDLED_POSTGRES_VERSION" ]; then \
        set -eu; \
        postgres_target=$(rustc -vV | sed -n 's/^host: //p'); \
        postgres_archive="postgresql-$NEOCLOUD_BUNDLED_POSTGRES_VERSION-$postgres_target.tar.gz"; \
        mkdir -p /root/.theseus/postgresql; \
        postgres_path="/root/.theseus/postgresql/$postgres_archive"; \
        curl --fail --location --retry 3 --silent --show-error \
            "https://github.com/theseus-rs/postgresql-binaries/releases/download/$NEOCLOUD_BUNDLED_POSTGRES_VERSION/$postgres_archive" \
            -o "$postgres_path"; \
        printf '%s  %s\n' "$NEOCLOUD_BUNDLED_POSTGRES_SHA256" "$postgres_path" | sha256sum --check; \
    fi
WORKDIR /src
COPY . .
# the console was built in its own stage; build.rs embeds it as it is
COPY --from=console /console/dist crates/neocloud/console/dist
ENV NEOCLOUD_SKIP_CONSOLE_BUILD=1
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target,id=${NEOCLOUD_BUNDLED_POSTGRES_SHA256:-/src/target} \
    if [ -n "$NEOCLOUD_BUNDLED_POSTGRES_VERSION" ]; then \
        export POSTGRESQL_VERSION="=$NEOCLOUD_BUNDLED_POSTGRES_VERSION"; \
    fi \
    && cargo build --profile release-neocloud --bin neocloud --features "$NEOCLOUD_BUILD_FEATURES" \
    && cp target/release-neocloud/neocloud /usr/local/bin/neocloud \
    && strip /usr/local/bin/neocloud

FROM debian:bookworm-slim
ARG VERSION
ARG REVISION
LABEL org.opencontainers.image.title="neocloud" \
      org.opencontainers.image.description="NeoCloud: hot-deploy Luau apps onto the neoc VM, one node to a cluster" \
      org.opencontainers.image.source="https://github.com/flying-dice/neoc" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${REVISION}"
# curl: the health check, and the embedded Postgres server's first-start download. xz/ca-certificates: unpacking it.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl xz-utils \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /var/lib/neocloud neocloud \
    && mkdir -p /var/lib/neocloud/bundles /opt/neocloud/native && chown -R neocloud /var/lib/neocloud
COPY --from=builder /usr/local/bin/neocloud /usr/local/bin/neocloud
# in a container the node listens on every interface and keeps its state (and an embedded Postgres) in the volume
ENV NEOCLOUD_LISTEN=0.0.0.0:8080 \
    NEOCLOUD_DATA_DIR=/var/lib/neocloud \
    NEOCLOUD_POSTGRES_DIR=/var/lib/neocloud/postgres-server
VOLUME /var/lib/neocloud
USER neocloud
WORKDIR /var/lib/neocloud
EXPOSE 8080
HEALTHCHECK --interval=5s --timeout=3s --start-period=120s --retries=12 \
    CMD curl -fsS http://127.0.0.1:8080/api/healthz || exit 1
ENTRYPOINT ["neocloud"]
CMD ["serve"]
