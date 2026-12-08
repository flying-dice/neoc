# syntax=docker/dockerfile:1.7
# The `neoc` runtime as a container. Build from the repository root:
#   docker build -t neoc .
#   docker run --rm neoc --version
#   docker run --rm -v "$PWD:/app" neoc run --allow @neoc/time main.luau
#
# Libraries: mount them. Point LUA_PATH at Luau libraries; reach a native module through an alias in the app's .luaurc
# (`{ "aliases": { "my_lib": "/opt/neoc/native/my_lib" } }`, then `require("@my_lib")`): LUA_CPATH changes nothing,
#   docker run --rm -v "$PWD/libs:/opt/neoc/native:ro" -v "$PWD:/app" neoc run --allow my_lib main.luau
# A native module is allowed by its bare name and must be built against this neoc (the loader refuses a stale ABI).
# `--target native-test` builds crates/neoc-module/tests/fixture and loads it into this binary: it proves the binary's
# exported Luau symbols survive `strip`.

ARG VERSION=dev
ARG REVISION=unknown
# the git tag a release image is built from (v0.3.0), empty otherwise: `neoc init` pins a module to it, not to REVISION
ARG RELEASE_TAG=

# Toolchain pin: must match rust-toolchain.toml (checked by scripts/check-toolchain-pin.luau).
FROM rust:1.100.0-bookworm AS builder
ARG REVISION
ARG RELEASE_TAG
WORKDIR /src

# The whole workspace is needed: the `neoc` bin pulls neoc-vm, and neoc-abi's build script reads Cargo.lock.
# `crates/neoc/Cargo.toml` declares a `[[test]]` target, so `crates/neoc/tests` must stay in the context.
# `.dockerignore` keeps target/ and .git out. BuildKit cache mounts give dep + incremental caching (target/ is a
# cache mount, so the binary is copied out before the RUN ends). `strip` keeps .dynsym, which native modules link to.
# There is no .git in the context, so the commit comes in as REVISION (what `neoc init` pins a module's dependency to).
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    NEOC_GIT_REV="${REVISION#unknown}" NEOC_RELEASE_TAG="${RELEASE_TAG}" cargo build --release --bin neoc \
    && cp target/release/neoc /usr/local/bin/neoc \
    && strip /usr/local/bin/neoc

# Not the default target: a native module built in the image, loaded by the stripped binary.
FROM builder AS native-test
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/fixture-target \
    CARGO_TARGET_DIR=/fixture-target cargo build --release --manifest-path crates/neoc-module/tests/fixture/Cargo.toml \
    && mkdir -p /native && cp /fixture-target/release/libhello_native.so /native/hello_native.so
WORKDIR /t
RUN echo 'local m = require("@hello_native"); assert(m.greet("x") == "hello, x"); assert(m.add(1, 2) == 3); print("native ok")' > main.luau \
    && echo '{ "aliases": { "hello_native": "/native/hello_native" } }' > .luaurc \
    && /usr/local/bin/neoc run --allow hello_native main.luau | grep -q "native ok"

FROM debian:bookworm-slim AS runner
ARG VERSION
ARG REVISION
LABEL org.opencontainers.image.title="neoc" \
      org.opencontainers.image.description="The neoc Luau runtime" \
      org.opencontainers.image.source="https://github.com/flying-dice/neoc" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${REVISION}"
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /home/neoc --uid 10001 neoc \
    && mkdir -p /app /opt/neoc/native && chown neoc /app
COPY --from=builder /usr/local/bin/neoc /usr/local/bin/neoc
WORKDIR /app
USER neoc
ENTRYPOINT ["neoc"]
