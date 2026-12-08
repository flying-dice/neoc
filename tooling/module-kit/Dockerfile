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

# The Lute that runs the kit itself (neoc-kit is Luau): Lute v1.0.0's own release binary for this architecture, the only
# thing fetched, checked against the digests of the release asset and of the binary in it (the pins of scripts/lute.sh,
# which `scripts/lute.sh` keeps in step with these), and nothing else is unpacked from the archive. It is /opt/kit/lute,
# not /usr/local/bin/lute: the Lute the `lute` references are measured against is the optimised build a run names (LUTE).
FROM debian:bookworm-slim AS lute
ARG TARGETARCH
RUN apt-get update -q \
 && apt-get install -yq --no-install-recommends ca-certificates curl unzip \
 && rm -rf /var/lib/apt/lists/*
RUN set -eu; \
    case "$TARGETARCH" in \
      amd64) asset=lute-linux-x86_64.zip; \
             sha=de7a6dab06b21df572c49257ec24a4cf1ecd54fb854de856aa377a1188255c95; \
             binsha=93a37a76e9419079c65f2f5934537520041b201c934ad386eb4087311e32bf57 ;; \
      arm64) asset=lute-linux-aarch64.zip; \
             sha=78638a2013f38e365b31272b60853eb74dc0e0e425a71d806c4930ebd004b318; \
             binsha=c234850e8a27354607267eb256507db54cd79457f3b7f97d374b2c1d9ca0d088 ;; \
      *) echo "no pinned Lute for $TARGETARCH" >&2; exit 1 ;; \
    esac; \
    mkdir -p /out /tmp/lute; \
    curl --retry 3 -fsSL "https://github.com/luau-lang/lute/releases/download/v1.0.0/$asset" -o /tmp/lute/lute.zip; \
    echo "$sha  /tmp/lute/lute.zip" | sha256sum -c -; \
    unzip -q -j /tmp/lute/lute.zip lute -d /tmp/lute/unpacked; \
    echo "$binsha  /tmp/lute/unpacked/lute" | sha256sum -c -; \
    install -m 755 /tmp/lute/unpacked/lute /out/lute; \
    /out/lute --version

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
      build-essential ca-certificates git util-linux valgrind linux-perf \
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
COPY --from=lute /out/lute /opt/kit/lute
COPY tooling/module-kit/harness.lua tooling/module-kit/neoc-kit tooling/module-kit/neoc-kit.luau tooling/module-kit/kit.luau /opt/kit/
COPY tooling/module-kit/lib /opt/kit/lib
COPY tooling/module-kit/parts /opt/kit/parts
RUN ln -s /opt/kit/neoc-kit /usr/local/bin/neoc-kit \
 && neoc --version && neoc-kit --help > /dev/null
WORKDIR /work
ENTRYPOINT ["/opt/kit/neoc-kit"]
CMD ["bench"]
