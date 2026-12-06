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

## Module performance tuning

For a module performance assignment, use the repository’s [tune-neoc-module skill](.agents/skills/tune-neoc-module/SKILL.md). It defines the control, profiling, paired measurement and worker handoff.

## Short change → test loops

Every runtime module is its own crate, so build and test the smallest crate that holds the change, never the
workspace:

- `std:*` is `neoc-vm-std`; a `lib:<m>` module is `neoc-vm-lib-<m>` (`crates/neoc-vm-lib/<m>`); the engine, lifecycle
  and host are `neoc-vm-core`.
- While iterating: `cargo check -p <crate> --all-targets`, then `cargo test -p <crate> <test name>` for the one test.
- Before calling it done: `cargo clippy -p <crate> --all-targets -- -D warnings` and `cargo test -p <crate>`.
- Once, at the end, the cross-module checks: `cargo test -p neoc-vm` (the scripts suite and the strict-Luau check,
  which link every module), then `scripts/check-neoc.sh`.

Native modules (a Rust crate a script loads with `require`, such as the former `vnd:*` modules) are not built here:
each lives in its own repository on `crates/neoc-module`, `crates/neoc-module-spec` and the module kit
(`tooling/module-kit`), and is distributed separately. See
[design 007](crates/neoc/requirements/designs/007-vendored-native-plugins.md).

## Logging and tracing in a script

The runtime records most failures without the script doing anything. Don't log these again:

- a `lib:` call that waits is a span, red when it raises, even when the script catches the error;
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
