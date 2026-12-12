# Agents

## Requirements first

Start every task by identifying the affected requirements in the relevant product or app's `requirements/index.md`. Read the applicable stories, acceptance criteria, decisions, and design before proposing or editing behavior. When a task links a Jira issue, reconcile it with those requirements.

For new or changed behavior, update the requirements before implementation. Record the intended outcome and verifiable acceptance criteria, along with any decisions the task leaves to the implementer. Add or update the corresponding acceptance checks before changing code. A bug fix against an existing requirement can start with the regression check for that criterion.

Treat existing code as evidence of what ships today. Resolve material conflicts between instructions and requirements before coding. Keep the change scoped to the applicable criteria, run the checks that exercise them, and update the requirements' status from the results.

## Plan, build, review

Four shared skills carry the house rules, each a submodule in `.agents/skills` linked from `.claude/skills`: [fd-plan](.agents/skills/fd-plan/SKILL.md) for requirements vaults, user stories and acceptance criteria; [fd-build](.agents/skills/fd-build/SKILL.md) for building, starting with the `.feature` files written from those criteria, then the coding standard, testing and coverage, performance, UI and the clean-code review with its `TODO: clean-code` markers; and [fd-review](.agents/skills/fd-review/SKILL.md) for self-review before asking for review and for reviewing a pull request; and [fd-coordinate](.agents/skills/fd-coordinate/SKILL.md) is how the main thread delegates, staying a clean coordinator that hands planning, building and review to workers in fresh, isolated contexts and integrates their branches itself. Change a skill in its own repository, never inside the submodule, then bump the pin here.

## Public concept guides and journal

After reading the product requirements, consult [the public concept guides](_docs/README.md) for the current user guidance. Maintain `_docs/<concept>/neoc.md` for standalone neoc users and `_docs/<concept>/neocloud.md` for NeoCloud app authors and operators. Use lowercase, hyphenated concept folders.

When a finding changes what users should do or expect, add `_docs/<concept>/log/YYYY-MM-DD-<slug>.md`. Record the observation, the conditions under which it holds, its practical consequence and a link to the evidence. Choose findings worth revisiting, such as a surprising limit, a measured improvement or a change in permissions. Routine changes need no journal entry.

In the same change, revise each affected product guide to reflect the latest supported conclusion and link to the relevant journal entry. Keep earlier entries as dated evidence. When a later finding supersedes one, link the two and update the current guide. Keep examples runnable and use public, shareable evidence without credentials, private tickets or machine-specific paths. Add a new concept to the guide index so readers can find it.

For cross-runtime benchmarks and GitHub regression evidence, follow the [performance-baseline skill](.agents/skills/performance-baseline/SKILL.md). Keep the capability matrix current when adding a library or product feature.

## External issues

Log a defect or limit found in an external project (Lute, Luau, mlua, any other) in `.issues/<project>/`, one file per issue, as [.issues/README.md](.issues/README.md) describes; we do not file upstream. Link the decision record that settles neoc's response when there is one.

## Lute compatibility

For any step of making neoc a drop-in replacement for Lute (story 030 in `crates/neoc/requirements/`), use the repository's [lute-compat skill](.agents/skills/lute-compat/SKILL.md): the local pull-request process, the worker brief, the gates and the review.

## Module performance tuning

For a module performance assignment, use the repository’s [tune-neoc-module skill](.agents/skills/tune-neoc-module/SKILL.md). It defines the control, profiling, paired measurement and worker handoff.

## Short change → test loops

Every runtime module is its own crate, so build and test the smallest crate that holds the change, never the
workspace:

- an `@neoc/<m>` module is in `neoc-vm-std` (the ones that mirror Rust's standard library, formerly `std:*`) or
  `neoc-vm-lib-<m>` (`crates/neoc-vm-lib/<m>`, formerly `lib:<m>`); the engine, lifecycle and host are `neoc-vm-core`.
- While iterating: `cargo check -p <crate> --all-targets`, then `cargo test -p <crate> <test name>` for the one test.
- Before calling it done: `cargo clippy -p <crate> --all-targets -- -D warnings` and `cargo test -p <crate>`.
- Once, at the end, the cross-module checks: `cargo test -p neoc-vm` (the scripts suite, which links every module) and
  `cargo test -p neoc-types` (the committed type definitions and the strict-Luau check), then
  `scripts/lute.sh run scripts/check-neoc.luau`.

Native modules (a Rust crate a script loads with `require`, such as the former `vnd:*` modules) are not built here:
each lives in its own repository on `crates/neoc-module`, `crates/neoc-module-spec` and the module kit
(`tooling/module-kit`), and is distributed separately. See
[design 007](crates/neoc/requirements/designs/007-vendored-native-plugins.md).

## CI: only what a change can affect

CI tests what a change can reach, not everything. [`scripts/affected.luau`](scripts/affected.luau) (Luau on the pinned Lute, tested by
`scripts/affected.test.luau`, which the `lint` job runs; its black-box spec is `scripts/features/affected.feature`, run by
`scripts/gherkin.luau`) is the one selector; the `affected` composite action
(`.github/actions/affected`) runs it for the event and every workflow reads its outputs from a `changes` job.

How it selects:

- The change is `github.event.before..sha` on a push and the merge base of the base branch on a pull request.
- Each changed file maps to the workspace package whose directory holds it (`cargo metadata`, deepest directory wins), then
  to every package that depends on it, transitively, by normal, dev and build dependencies. A change to `neoc-vm-core`
  fans out to nearly everything; one to a `lib` crate is the crate, `neoc-vm`, `neoc` and whatever else uses it.
- Products come from that set: `neoc` / `neocloud` (a binary is affected), `console`, `kit`, `images`, `spec_neoc` /
  `spec_neocloud` (the executable spec), `bench`, `deps` (a manifest or `Cargo.lock` changed: `cargo deny`).
- Documentation-only changes (`*.md`, `requirements/`, `_docs/`, `.claude/`, `.agents/`, `.issues/`) select no Rust, no images and
  no spec. An example project's README is spec input and does select the spec.
- A path the selector does not know selects everything: add it to the tables at the top of the script.

What forces a full run: a shared root (`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `clippy.toml`, `rustfmt.toml`,
`deny.toml`, `.cargo/`, `.github/workflows/`, `.github/actions/`, the selector and its tests), an unknown base (a new branch, a
force push, a first push), a tag, the nightly schedule (the safety net: a selector bug cannot hide a regression for
long), and a manual run. Force one by hand with Actions, "Run workflow", `full: true` (the default; `false` selects
against the default branch). Locally: `scripts/lute.sh run scripts/affected.luau --base origin/main --head HEAD --merge-base`.

How a job uses it: a job `needs: [changes]` and either takes a job-level `if:` on an output (a static job name that is
skipped still reports success), or, for a matrix whose expanded names are required checks, gates its steps on a value that
is empty when there is nothing to do (`ci.yml` `test`: `env.ARGS != ''`). Never run `cargo` bare when the list is empty.

Lockfiles outside the workspace: the examples, the kit example and the native fixture are Cargo projects of their own
whose committed `Cargo.lock` records workspace crates by path. The `lint` job runs `scripts/lute.sh run scripts/lockfiles.luau check` on every
change: it finds every tracked `Cargo.lock` but the root's that records a workspace crate, fails naming the file when one
records another version than the workspace's, and runs `cargo metadata --locked --offline` on the rest. A version bump
updates them with `cargo update --workspace --manifest-path <project>/Cargo.toml`; on a tag, the images workflow does so
for every project `scripts/lute.sh run scripts/lockfiles.luau list` finds.

Plugging in a new suite:

- A runtime crate's features (the `features/` folder of a crate under `crates/neoc-vm*`, such as
  `crates/neoc-vm-lute-native/process/features/`) run in `neoc`'s cucumber suite (`crates/neoc/tests/features.rs`),
  which finds those folders by each crate's `Cargo.toml` and drives the built binary: nothing to add. A change to the
  crate selects `neoc` through the dependent fan-out, so the suite runs. One crate's alone: `cargo test -p neoc --test
  features -- --input "$PWD/<crate>/features/*.feature"`. The pattern (layout, coverage gates, seams, markers) is in
  the [lute-compat skill](.agents/skills/lute-compat/SKILL.md#per-crate-features-and-coverage).
- A per-crate `.feature` suite that is a cargo test target of its own (next to the crate's README) runs with its crate in
  `test` through `cargo test $ARGS`: nothing to add. Its crate's dependents run it again when the crate changes, as they
  should.
- A suite that is its own step or job: `needs: [changes]` and `if: needs.changes.outputs.<neoc|neocloud|kit|bench|...> == 'true'`
  for a job, or `if: env.ARGS != ''` for a step of `test`. Expose a new output by adding a key in `select()` and the
  `ci.yml` `changes` outputs; add a unit test in `scripts/affected.test.luau`.
- A new kind of path (a new top-level folder): add it to the tables in `scripts/affected.luau` with a test.
- A `.feature` suite that runs through spec/ or the kit belongs to `spec_*` or `kit`; the selector already routes
  `spec/neoc`, `spec/neocloud` and `tooling/module-kit` to them.

A subset run builds only the affected packages, so cargo's feature unification is over them, not the workspace (the same
as `cargo test -p <crate>` while iterating); the nightly full run is what proves the combination.

## Before you push: run CI locally

CI confirms a change; it is not where failures are found. Before every push, run locally every CI step the change
selects, as close to the runner as this machine allows. Push once, when they all pass. Never iterate by pushing, waiting
for runners, fixing and pushing again: each round costs an image build and a full suite on the runners and can take an
hour. A coordinator writes this rule into every worker's brief.

1. **Select the steps.** Run `scripts/lute.sh run scripts/affected.luau --base origin/main --head HEAD --merge-base` (put the
   PR's base in place of `main`). Its outputs (`rust`, `cargo_args`, `neoc`, `neocloud`, `console`, `kit`, `images`, `deps`, `lute`,
   `spec_*`, `full`) are what each workflow keys on below. A change to `.github/` or to a shared root selects everything.
2. **Run each selected job's steps,** reading the commands from the workflow, not from memory: the workflow is the
   source of truth. This table maps each job to where it runs locally:

   | CI job (workflow) | When | Run locally |
   | --- | --- | --- |
   | `lint` (`ci.yml`) | always | every `scripts/lute.sh run scripts/*.luau` step of the job, `scripts/lute.check.sh`, `pwsh -NoProfile -File scripts/lute.check.ps1`, `pipx run ruff==0.17.6 check --select F spec`, `cargo fmt --check`, `cargo clippy --all-targets <cargo_args>` |
   | `deny` (`ci.yml`) | `deps` | `cargo deny check` |
   | `test (ubuntu-latest)` (`ci.yml`) | `rust` | in Linux (WSL): `NEOC_FEATURES_SELFCHECK=1 cargo test --no-fail-fast <cargo_args>`, then the job's NeoCloud and module steps (`crates/neocloud/features/run.sh …`, `spec/run.luau neocloud --file …`, the `greeting.patch` features) when `neocloud` / `neoc` |
   | `test (windows-latest)` (`ci.yml`) | `rust` | on the Windows host: the same `cargo test` with `CUCUMBER_FILTER_TAGS='not @needs-docker and not @needs-lute and not @needs-luau-lsp'`, then the Windows paired-suite step |
   | `test (macos-latest)` (`ci.yml`) | `rust` | only on a Mac (`CUCUMBER_FILTER_TAGS='not @needs-docker and not @needs-luau-lsp'`). Elsewhere it can't run: say so in the PR, and review any `cfg(target_os = "macos")` or path code by hand |
   | `image:<name> (amd64)` (`images.yml`) | `images` | `docker build -f <dockerfile> -t <name>:smoke .` for `neoc` (`Dockerfile`), `neocloud` (`crates/neocloud/Dockerfile`), `neoc-module-kit` (`tooling/module-kit/Dockerfile`), then that image's smoke-test step from the workflow |
   | `image:<name> (arm64)` (`images.yml`) | `images`, when a Dockerfile, a build script or arch-specific code changed | `docker buildx build --platform linux/arm64 -f <dockerfile> .` (QEMU: slow, but it catches what breaks only on arm64) |
   | `spec (docker target)` (`spec.yml`) | `spec_neoc` / `spec_neocloud` | build `neoc:spec-ci` (`Dockerfile`), `neoc-native-builder:spec-ci` (`--target native-test`) and `neocloud:spec-ci`; then `NEOC_IMAGE=… NEOCLOUD_IMAGE=… NEOC_NATIVE_BUILDER_IMAGE=… scripts/lute.sh run spec/run.luau <neoc|neocloud> --target docker --receipts r.json`, and check that `r.json` records `"complete": true` and `"exit": 0`. For the console add `pytest neocloud/ui --target docker` from `spec/` |
   | `NeoCloud features (Karate)` (`spec.yml`) | `neocloud` / `console` | `NEOCLOUD_IMAGE=neocloud:spec-ci crates/neocloud/features/run.sh` (or `NEOCLOUD_BIN=<debug binary>` when the job runs on the binary) |
   | `workflow-lint` | `.github/` changed | `actionlint`, and the workflow's `python3 -I scripts/*.test.py` steps |
   | `build:windows-x86_64` (`release.yml`) | release or packaging changes | in WSL with `mingw-w64`: `cargo build --release -p neoc --target x86_64-pc-windows-gnu`, then `scripts/lute.sh run scripts/windows-binary.luau imports …` |

3. **Cover the platforms.**
   - On Windows, run the Linux lane, every Docker step and the cross build in WSL 2 (Ubuntu, with Docker Desktop's WSL
     integration), and the Windows lane on the host.
   - On macOS, run the macOS lane on the host and the Linux lane and Docker steps in a Linux container or VM.
   - On Linux, the Windows lane can't run; the mingw cross build and a review of `cfg(windows)` code are what remain.
   - Every Linux job (`lint` included) runs in WSL, not Git Bash: many `scripts/*.luau` checks fail under Git Bash
     because they expect Linux tools and paths.
   - Give WSL its own clone in the Linux file system, at the same commit, with its own target directory. Building on
     `/mnt/<drive>` is several times slower, and sharing one `target/` between Windows and Linux rebuilds everything on
     each switch. That clone must keep Linux line endings: with Windows ones every shell script fails with
     `bash\r: No such file or directory`. If `git config --global core.autocrlf` in WSL says `true`, set it to `input`
     there. Setting it only in the clone misses its submodules.

     ```sh
     git clone --no-checkout /mnt/f/neoc ~/src/neoc   # once
     cd ~/src/neoc && git fetch /mnt/f/neoc <branch>:<branch> +refs/remotes/origin/main:refs/remotes/origin/main
     git checkout -f <branch> && git submodule update --init --recursive
     ```
4. **Run the steps the change reaches in full, not a sample.** A change to the console runs the console suites, and a
   change to the NeoCloud API runs the API spec on the docker target, even if `cargo test` passed.
5. **Report what couldn't run.** If a step can't run here (macOS without a Mac, a native arm64 runner, a step that needs a
   repository secret), list it in the PR description with the reason. Everything else is listed as run and passing.
6. **When CI fails anyway, reproduce it locally first.** Rerun the failing step locally and fix it there. Then rerun
   the whole local set the change selects, and push once. A CI failure that doesn't reproduce locally is a gap between
   this guide and the workflow: fix the guide or the workflow in the same change.

## Logging and tracing in a script

The runtime records most failures without the script doing anything. Don't log these again:

- an `@neoc/*` call that waits is a span, red when it raises, even when the script catches the error;
- in NeoCloud, each request is a span, and a handler that raises is logged as an error, with its location;
- a background task that fails with nothing waiting for it is logged as an error.

What only the script can say, and so must:

- **A failure it catches and turns into something for the person**: a status, a fallback value, an error swallowed in a
  loop. Log it once, where it is caught: `tracing.warn("<what could not be done>", { error = tostring(err), <what it
  was about> })`. The message is plain words; the original error goes in `error`.
- **Background work's turning points**: things with no call around them, such as a watcher or feed that stops or comes
  back. Log each turning point once, never on every poll.
- **Spans**: put a span around a step only when knowing which step took the time or failed helps. Name it for what is
  being done (`tracing.span("pull image", { image = ... })`).

Choosing the level:

- `error`: a bug, or work lost.
- `warn`: expected, and outside the script's control (the network is down, the person gave a bad value).
- `info`: a change of state that nobody asked for at that moment.
- `debug`: detail.

Never log a secret's value (passwords, tokens, keys, environment values).
