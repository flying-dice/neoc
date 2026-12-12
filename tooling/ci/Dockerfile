# syntax=docker/dockerfile:1.7
# The one environment every Linux CI job runs in, locally and on GitHub (decision 042,
# crates/neoc/requirements/decisions/042-ci-runs-in-one-pinned-image-from-one-script.md). Build from the repository root:
#
#   docker build -f tooling/ci/Dockerfile -t neoc-ci .
#
# and run a job with tooling/ci/run.sh, which mounts the checkout and the Docker socket:
#
#   tooling/ci/run.sh scripts/ci.luau --affected
#
# Every tool version and checksum a Linux job uses is declared here, or in the file this copies and runs
# (rust-toolchain.toml, scripts/lute.sh, spec/requirements.txt): nowhere else. The build context is only what
# Dockerfile.dockerignore admits, and the image's tag (`scripts/ci.luau image-tag`) is a hash of exactly that context.
# The image runs as whatever user tooling/ci/run.sh passes (the caller's), so the tool folders are world-writable.

FROM rhysd/actionlint:1.7.12@sha256:b1934ee5f1c509618f2508e6eb47ee0d3520686341fec936f3b79331f9315667 AS actionlint
# bun: the version the neocloud image's console stage uses (crates/neocloud/Dockerfile)
FROM oven/bun:1.4 AS bun
# Java 21 for Karate: Eclipse Temurin's runtime, as CI's setup-java gave it (distribution temurin, version 21), from its
# official image (Adoptium's apt repository stalls downloads now and then)
FROM eclipse-temurin:21-jre-noble AS java

FROM ubuntu:24.04
ARG DEBIAN_FRONTEND=noninteractive
SHELL ["/bin/bash", "-euo", "pipefail", "-c"]

# The base: compilers, the mingw-w64 cross toolchain (release.yml's Windows build), strace (story 040's fault test),
# procps (the Lute scoreboard stops and finds a hung run with pkill and pgrep), Python 3.12 (Ubuntu 24.04's own), and
# what the tools below are fetched and unpacked with.
# apt retries a stalled or failed download instead of waiting on it for good
RUN printf 'Acquire::Retries "5";\nAcquire::http::Timeout "30";\nAcquire::https::Timeout "30";\n' > /etc/apt/apt.conf.d/80-neoc-ci \
    && apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential ca-certificates curl file git gnupg jq pkg-config sudo unzip xz-utils zip \
        mingw-w64 strace binutils procps \
        python3 python3-venv python3-pip \
    && rm -rf /var/lib/apt/lists/*

# Vendor apt repositories, each with its signing key: Docker (CLI, buildx, compose; the daemon is the host's, through
# its socket), Google Chrome (Karate's browser) and PowerShell (the launcher's Windows check runs under pwsh on Linux too).
RUN install -d -m 0755 /etc/apt/keyrings \
    && curl --retry 3 -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc \
    && echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/docker.asc] https://download.docker.com/linux/ubuntu noble stable" \
        > /etc/apt/sources.list.d/docker.list \
    && curl --retry 3 -fsSL https://dl.google.com/linux/linux_signing_key.pub | gpg --dearmor -o /etc/apt/keyrings/google.gpg \
    && echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/google.gpg] https://dl.google.com/linux/chrome/deb/ stable main" \
        > /etc/apt/sources.list.d/google-chrome.list \
    && curl --retry 3 -fsSL https://packages.microsoft.com/config/ubuntu/24.04/packages-microsoft-prod.deb -o /tmp/ms.deb \
    && dpkg -i /tmp/ms.deb && rm /tmp/ms.deb \
    && apt-get update \
    && apt-get install -y --no-install-recommends \
        docker-ce-cli docker-buildx-plugin docker-compose-plugin \
        google-chrome-stable powershell libasound2t64 \
    && rm -rf /var/lib/apt/lists/*

# actionlint and the shellcheck it runs over `run:` blocks: the workflow-lint job's pinned image's own binaries
COPY --from=actionlint /usr/local/bin/actionlint /usr/local/bin/shellcheck /usr/local/bin/
COPY --from=bun /usr/local/bin/bun /usr/local/bin/bun
COPY --from=java /opt/java/openjdk /opt/java/openjdk
ENV JAVA_HOME=/opt/java/openjdk PATH=/opt/java/openjdk/bin:$PATH
RUN ln -s /usr/local/bin/bun /usr/local/bin/bunx

# Rust: exactly what rust-toolchain.toml pins (channel, profile, components), plus the Windows GNU target of the
# release's cross build. rustup itself is the installer's current release; the toolchain is the pin.
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
COPY rust-toolchain.toml /opt/neoc-ci/rust-toolchain.toml
RUN curl --retry 3 -fsSL https://sh.rustup.rs -o /tmp/rustup-init.sh \
    && sh /tmp/rustup-init.sh -y --no-modify-path --profile minimal --default-toolchain none \
    && rm /tmp/rustup-init.sh \
    && cd /opt/neoc-ci \
    && rustup toolchain install \
    && rustup default "$(sed -n 's/^channel *= *"\(.*\)"/\1/p' rust-toolchain.toml)" \
    && rustup target add x86_64-pc-windows-gnu \
    && rustc --version && cargo fmt --version && cargo clippy --version \
    && chmod -R a+rwX "$RUSTUP_HOME" "$CARGO_HOME"

# cargo-deny (the deny job) and luau-lsp (the strict type checks of the test job), each checked against its digest
ARG CARGO_DENY_VERSION=0.22.0
ARG CARGO_DENY_SHA256=98c56e6a408bfa5c3c60744b6015aaa6aa08f743fdeb88386d06fca035bb1786
ARG LUAU_LSP_VERSION=1.70.1
ARG LUAU_LSP_SHA256=1a2ea1ae4f98f8946cefd970a4b54853e11ab4775e6932faa7f60cf920346567
RUN base="cargo-deny-${CARGO_DENY_VERSION}-x86_64-unknown-linux-musl" \
    && curl --retry 3 -fsSL -o /tmp/cargo-deny.tar.gz \
        "https://github.com/EmbarkStudios/cargo-deny/releases/download/${CARGO_DENY_VERSION}/${base}.tar.gz" \
    && echo "${CARGO_DENY_SHA256}  /tmp/cargo-deny.tar.gz" | sha256sum -c - \
    && tar -xzf /tmp/cargo-deny.tar.gz -C /usr/local/bin --strip-components=1 "${base}/cargo-deny" \
    && rm /tmp/cargo-deny.tar.gz \
    && curl --retry 3 -fsSL -o /tmp/luau-lsp.zip \
        "https://github.com/JohnnyMorganz/luau-lsp/releases/download/${LUAU_LSP_VERSION}/luau-lsp-linux-x86_64.zip" \
    && echo "${LUAU_LSP_SHA256}  /tmp/luau-lsp.zip" | sha256sum -c - \
    && unzip -q -o /tmp/luau-lsp.zip -d /usr/local/bin && chmod +x /usr/local/bin/luau-lsp && rm /tmp/luau-lsp.zip \
    && cargo-deny --version && luau-lsp --version

# The pinned Lute, fetched and checked by the repository's own launcher (its pins live there). The release zip stays in
# the image and LUTE_ARCHIVE points the launcher at it, so scripts/lute.sh in a mounted checkout installs Lute from it
# without touching the network.
COPY scripts/lute.sh /opt/neoc-ci/scripts/lute.sh
RUN cp "$(/opt/neoc-ci/scripts/lute.sh --archive)" /opt/neoc-ci/lute.zip \
    && ln -s "$(/opt/neoc-ci/scripts/lute.sh --path)" /usr/local/bin/lute \
    && chmod -R a+rX /opt/neoc-ci \
    && lute --version
ENV LUTE_ARCHIVE=/opt/neoc-ci/lute.zip

# The embedded Postgres server a NeoCloud node runs. A node without one downloads the latest release from GitHub on its
# first start (rate limited without a token, and a flake in CI), so it is here: the pin and digest the offline
# performance build uses, unpacked where postgresql_embedded looks for an installed version (NEOCLOUD_POSTGRES_DIR/<version>).
ARG POSTGRES_VERSION=19.0.0
ARG POSTGRES_SHA256=ec7044fb9e2f1126383a869e463c8028d403d161c6a4a88501f43ca64112b623
RUN archive="postgresql-${POSTGRES_VERSION}-x86_64-unknown-linux-gnu.tar.gz" \
    && curl --retry 3 -fsSL -o "/tmp/$archive" \
        "https://github.com/theseus-rs/postgresql-binaries/releases/download/${POSTGRES_VERSION}/$archive" \
    && echo "${POSTGRES_SHA256}  /tmp/$archive" | sha256sum -c - \
    && mkdir -p "/opt/neocloud/postgres-server/${POSTGRES_VERSION}" \
    && tar -xzf "/tmp/$archive" -C "/opt/neocloud/postgres-server/${POSTGRES_VERSION}" --strip-components=1 \
    && rm "/tmp/$archive" \
    && "/opt/neocloud/postgres-server/${POSTGRES_VERSION}/bin/postgres" --version
ENV NEOCLOUD_POSTGRES_DIR=/opt/neocloud/postgres-server

# Python: the executable spec's requirements, Playwright's Chromium with its system libraries, ruff (the lint job's
# pyflakes rules over spec/), and pyflakes, which actionlint runs over a workflow's Python steps (the version the
# pinned actionlint image above carries), in one virtual environment on PATH.
ENV VIRTUAL_ENV=/opt/venv PLAYWRIGHT_BROWSERS_PATH=/opt/ms-playwright PATH=/opt/venv/bin:$PATH
COPY spec/requirements.txt /opt/neoc-ci/spec/requirements.txt
RUN python3 -m venv /opt/venv \
    && pip install --no-cache-dir -r /opt/neoc-ci/spec/requirements.txt ruff==0.17.6 pyflakes==3.4.0 \
    && playwright install --with-deps chromium \
    && rm -rf /var/lib/apt/lists/* \
    && chmod -R a+rX /opt/venv /opt/ms-playwright \
    && ruff --version && pyflakes --version

# Karate's Chrome has no user namespaces in a container: run.sh passes these (karate-config.js)
ENV KARATE_CHROME_ARGS="--no-sandbox --disable-gpu --disable-dev-shm-usage" \
    CARGO_TERM_COLOR=always \
    NEOC_CI_IMAGE=1

# `docker run … <image> scripts/ci.luau --affected`: the arguments are a Luau script of the mounted checkout and its
# arguments, run by the checkout's pinned Lute, as a user /etc/passwd names (entrypoint.sh adds the caller's)
COPY tooling/ci/entrypoint.sh /usr/local/bin/neoc-ci-entrypoint
RUN chmod 0755 /usr/local/bin/neoc-ci-entrypoint && chmod 0666 /etc/passwd
ENTRYPOINT ["/usr/local/bin/neoc-ci-entrypoint"]
