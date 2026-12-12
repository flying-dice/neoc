---
type: decision
decided_on: 2026-12-12
---

# CI runs in one pinned image, from one script, the same way locally

Decided by the user, 12 December 2026. "I dislike lots of custom CI in a GitHub action, but I'd rather avoid multiple places of CI environment declaration." Agents were finding failures by pushing and waiting for GitHub's runners, because a local run and a CI run were not the same thing: the tools were installed by workflow steps, and the commands lived in `run:` blocks that had to be copied by hand.

**One environment.** [`tooling/ci/Dockerfile`](../../../../tooling/ci/Dockerfile) (Ubuntu 24.04) holds every tool the Linux jobs use: the Rust toolchain `rust-toolchain.toml` pins (with the mingw target), the pinned Lute (fetched and checked by `scripts/lute.sh`), luau-lsp, cargo-deny, ruff, actionlint with its shellcheck and pyflakes, bun, Java 21 (Temurin), Chrome, Python 3.12 with `spec/requirements.txt` and Playwright's Chromium, PowerShell, mingw-w64, procps, the Docker CLI with buildx and compose, and the embedded Postgres server NeoCloud's nodes would otherwise download. Each version and checksum is declared once: in that Dockerfile, or in the file it copies and runs (`rust-toolchain.toml`, `scripts/lute.sh`, `spec/requirements.txt`). The image is `ghcr.io/flying-dice/neoc-ci:<hash>`, where the hash is the content of its build context (the files `tooling/ci/Dockerfile.dockerignore` admits), so a change that alters the image uses its own build.

**One definition of each job.** [`scripts/ci.luau`](../../../../scripts/ci.luau) `<job>` runs a job's steps; the workflows hold no build or test commands. It reads the selection of [`scripts/affected.luau`](../../../../scripts/affected.luau) and runs only what is selected. `scripts/ci.luau --affected` runs every selected job, cheapest first, stops at the first failure and writes a receipt.

**Thin workflows.** A Linux job checks out, runs the image with the workspace and the Docker socket mounted (`tooling/ci/run.sh`), and calls `scripts/ci.luau <job>`. YAML keeps only what GitHub must own: triggers, the `changes` job, matrices and required-check names, permissions, secrets, artifacts, caches, registry logins and pushes. The Windows and macOS lanes, and the native arm64 lanes, cannot use the image; they run the same `scripts/ci.luau` job on the host, with only `rust-toolchain.toml` and the Lute launchers as their tools.

## Acceptance criteria

1. Every tool version and checksum a Linux CI job uses is declared once, in `tooling/ci/Dockerfile` or in a file it runs; no workflow installs a tool.
2. The image's tag is derived from its build context; a pull request that changes the context builds and uses its own image, and a tag already published is never rebuilt.
3. `ci.yml`'s `lint`, `deny` and `test` jobs, `spec.yml`'s `features` and `spec` jobs and `images.yml`'s build and smoke tests run `scripts/ci.luau <job>`; their `run:` blocks hold no build or test commands. Required check names do not change.
4. `scripts/ci.luau <job>` runs only what the selector selects, and says why a step was skipped.
5. `scripts/ci.luau --affected [--base <ref>]` runs the selected jobs in order (lint, unit tests, the changed `.feature` files, image builds, the docker-target spec and the browser suites), stops at the first failure and writes a receipt naming the commit, each step and its result (pass, fail, or skipped with the reason). `--receipt-markdown` prints that receipt as the "Ran locally" section of a pull request.
6. `scripts/ci.luau` has unit tests, `scripts/ci.test.luau`, run by the `lint` job.
7. Network downloads the script makes are retried briefly; every place that may call GitHub's API gets a token; the embedded Postgres server is in the image, so a node in a CI job does not download it.
8. A script that needs Linux refuses under Git Bash, saying to run it in WSL or the CI image.
9. The Windows and macOS lanes run `scripts/ci.luau test` on the host.

## Consequences

- `act` is not needed: the image is the runner's environment.
- The image's first build on a branch that changes it adds that build to the run (about twenty minutes); later runs pull it.
- Docker Desktop runs containers in a VM whose network is not the host's, so a `--network host` container there cannot reach a port another container publishes on 127.0.0.1, and `host-gateway` leads to the Windows or macOS host. `tooling/ci/run.sh` therefore runs the CI container on a native `docker:dind` engine when the daemon is Docker Desktop, where both behave as on a GitHub runner.
- The image is amd64 only. The arm64 image builds and the native arm64 tests run `scripts/ci.luau` on the arm64 runner's host.

## Related

- [AGENTS.md, "Before you push: run CI locally"](../../../../AGENTS.md)
- [AGENTS.md, "CI: only what a change can affect"](../../../../AGENTS.md)
