# One image holds both runtimes: Lute v1.0.0 built as its release is meant to be, and the Rust toolchain that builds
# neoc from the checkout. bench.sh builds neoc inside a container of this image (its cargo target in a named volume)
# and runs the paired trials in another, so Lute and neoc run in the same Linux container on the same machine.

# Lute v1.0.0 as its project publishes it (the static `bin` variant). Its linux-aarch64 binary is unoptimised: the
# release workflow configures the build twice and the second configure drops CMAKE_BUILD_TYPE=Release (see
# results/2026-12-06-lute-reference.md). It stays in the image as /usr/local/bin/lute-published, and runs luthier below.
FROM ghcr.io/luau-lang/lute:bin-1.0.0@sha256:ad4dcce9e1dd9e853cdbe702a06fe0fbf8c6c7d10909d732dab56a0893cf0acc AS lute-published

# Lute v1.0.0 from its tag, built the way its release workflow intends: luthier, Release, clang 14 on Ubuntu 22.04
# (the compiler of the published binaries), configured once so the build type holds. This is the reference binary.
FROM ubuntu:22.04@sha256:b000e69a50ff940390233025e7a337fb8469b509e2334fa4d018ac30f3e18cdb AS lute-release
ARG LUTE_TAG=v1.0.0
ARG LUTE_COMMIT=a4fbce2b78fe307878c2dfe594e753c33a574836
RUN apt-get update -qq \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
        git clang ninja-build ca-certificates python3-pip build-essential perl golang-go \
    && pip3 install -q 'cmake==3.31.6' \
    && rm -rf /var/lib/apt/lists/*
COPY --from=lute-published /lute /usr/local/bin/lute-published
RUN git clone --quiet --depth 1 --branch "$LUTE_TAG" https://github.com/luau-lang/lute.git /lute \
    && test "$(git -C /lute rev-parse HEAD)" = "$LUTE_COMMIT"
WORKDIR /lute
# luthier fetches each dependency by its tune file's branch (this git predates --revision); pin each to its revision
RUN lute-published tools/luthier.luau fetch Lute.CLI \
    && for tune in extern/*.tune; do \
        name=$(sed -nE 's/^name *= *"(.*)"/\1/p' "$tune"); rev=$(sed -nE 's/^revision *= *"(.*)"/\1/p' "$tune"); \
        if [ "$(git -C "extern/$name" rev-parse HEAD)" != "$rev" ]; then \
            git -C "extern/$name" fetch --quiet --depth 1 origin "$rev" || exit 1; \
            git -C "extern/$name" checkout --quiet "$rev" || exit 1; \
        fi; \
        test "$(git -C "extern/$name" rev-parse HEAD)" = "$rev" || exit 1; \
    done
RUN lute-published tools/luthier.luau configure Lute.CLI --config release --c-compiler clang --cxx-compiler clang++ \
    && grep -q '^CMAKE_BUILD_TYPE:STRING=Release$' build/release/CMakeCache.txt \
    && lute-published tools/luthier.luau build Lute.CLI --config release --c-compiler clang --cxx-compiler clang++ \
    && cp build/release/lute/cli/lute /lute-release \
    && /lute-release --version

# The toolchain rust-toolchain.toml pins (1.100.0), on Debian 13 like Lute's own `debian` image; it carries python3.
FROM rust:1.100.0-trixie@sha256:e84068000361bf3d4a5ba2b7647f62893528b1eb9f847d7a23b493f5ce8ea254

# the components rust-toolchain.toml lists, so a build does not fetch them each time
RUN rustup component add rustfmt clippy
COPY --from=lute-release /lute-release /usr/local/bin/lute
COPY --from=lute-published /lute /usr/local/bin/lute-published
RUN lute --version && lute-published --version
