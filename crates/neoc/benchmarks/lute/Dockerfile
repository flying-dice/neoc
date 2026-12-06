# One image holds both runtimes: Lute as published, and the Rust toolchain that builds neoc from the checkout.
# bench.sh builds neoc inside a container of this image (its cargo target in a named volume) and runs the paired
# trials in another, so Lute and neoc run in the same Linux container on the same machine.

# Lute v1.0.0, the release decision 026 pins, as its project publishes it (the static `bin` variant).
FROM ghcr.io/luau-lang/lute:bin-1.0.0@sha256:ad4dcce9e1dd9e853cdbe702a06fe0fbf8c6c7d10909d732dab56a0893cf0acc AS lute

# The toolchain rust-toolchain.toml pins (1.100.0), on Debian 13 like Lute's own `debian` image; it carries python3.
FROM rust:1.100.0-trixie@sha256:e84068000361bf3d4a5ba2b7647f62893528b1eb9f847d7a23b493f5ce8ea254

# the components rust-toolchain.toml lists, so a build does not fetch them each time
RUN rustup component add rustfmt clippy
COPY --from=lute /lute /usr/local/bin/lute
RUN lute --version
