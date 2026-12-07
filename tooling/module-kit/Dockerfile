# syntax=docker/dockerfile:1.7
# The neoc module kit: everything a native module repository needs to test, bench and profile its module, in one
# image per NeoC version. OpenResty (the performance baseline), the neoc built from this commit of NeoC, NeoC's Rust
# toolchain, the bench harness, the profilers and the coverage tools. A module repository mounts itself at /work:
#
#   docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:<neoc> spec
#
# Build from the repository root (the build compiles neoc from this checkout):
#
#   docker build -f tooling/module-kit/Dockerfile --build-arg REVISION="$(git rev-parse HEAD)" -t neoc-module-kit:dev .
#
# Tools: tooling/module-kit/README.md. Published as ghcr.io/flying-dice/neoc-module-kit by .github/workflows/images.yml, with
# the same tags as ghcr.io/flying-dice/neoc.

ARG VERSION=dev
ARG REVISION=unknown
# the git tag a release image is built from (v0.3.0), empty otherwise: `neoc init` pins a module to it, not to REVISION
ARG RELEASE_TAG=
ARG OPENRESTY_IMAGE=openresty/openresty:1.31.9.1-bookworm@sha256:1c4ced6df732a7c7fdf8a53b9608827768d8c76590daa29f52d4e063a5667d35

# neoc, built as the root Dockerfile builds it (same toolchain pin, same command), from the same checkout: the kit
# carries the neoc of the NeoC commit it is published from, never another revision.
# Toolchain pin: must match rust-toolchain.toml (checked by scripts/check-toolchain-pin.sh).
FROM rust:1.100.0-bookworm AS neoc
ARG REVISION
ARG RELEASE_TAG
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    NEOC_GIT_REV="${REVISION#unknown}" NEOC_RELEASE_TAG="${RELEASE_TAG}" cargo build --release --bin neoc \
    && cp target/release/neoc /usr/local/bin/neoc \
    && strip /usr/local/bin/neoc

FROM rust:1.100.0-bookworm AS tools
# llvm-profdata and llvm-cov, for both coverage gates (`coverage-units` through cargo-llvm-cov, `spec --coverage`
# directly); they match the toolchain's LLVM. rustfmt and clippy, for `lint`.
RUN rustup component add llvm-tools rustfmt clippy
ARG CARGO_LLVM_COV_VERSION=0.9.3
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo install --locked --root /out "cargo-llvm-cov@$CARGO_LLVM_COV_VERSION"
ARG INFERNO_VERSION=0.12.8
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo install --locked --root /out "inferno@$INFERNO_VERSION"
# The runner for a module's gungraun unit benches; a module's gungraun dev-dependency must be this version (the kit
# refuses another).
ARG GUNGRAUN_VERSION=0.20.1
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo install --locked --root /out "gungraun-runner@$GUNGRAUN_VERSION"

FROM ${OPENRESTY_IMAGE}
ARG VERSION
ARG REVISION
ARG GUNGRAUN_VERSION=0.20.1
LABEL org.opencontainers.image.title="neoc-module-kit" \
      org.opencontainers.image.description="Test, bench and profile a native neoc module against OpenResty" \
      org.opencontainers.image.source="https://github.com/flying-dice/neoc" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${REVISION}"
RUN apt-get update -q \
 && apt-get install -yq --no-install-recommends \
      build-essential ca-certificates git python3 python3-yaml util-linux valgrind linux-perf \
 && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/cache/cargo \
    PATH=/usr/local/cargo/bin:$PATH \
    KIT_HOME=/opt/kit \
    KIT_CACHE=/cache \
    NEOC_KIT_VERSION=${VERSION} \
    NEOC_KIT_GUNGRAUN=${GUNGRAUN_VERSION}
COPY --from=tools /usr/local/rustup /usr/local/rustup
COPY --from=tools /usr/local/cargo/bin /usr/local/cargo/bin
COPY --from=tools /out/bin/ /usr/local/bin/
COPY --from=neoc /usr/local/bin/neoc /usr/local/bin/neoc
COPY tooling/module-kit/harness.lua tooling/module-kit/neoc-kit /opt/kit/
RUN ln -s /opt/kit/neoc-kit /usr/local/bin/neoc-kit \
 && neoc --version && neoc-kit --help > /dev/null
WORKDIR /work
ENTRYPOINT ["/opt/kit/neoc-kit"]
CMD ["bench"]
