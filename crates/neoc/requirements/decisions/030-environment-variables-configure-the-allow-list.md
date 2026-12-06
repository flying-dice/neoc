---
type: decision
decided_on: 2026-12-06
---

# Environment variables configure the allow list, alongside the flags

Decided by the product owner, 6 December 2026: "Envars work alongside cli args to configure allow list." Wherever neoc accepts `--allow` (and `-A`), an environment variable says the same thing, and the two are combined: a module is allowed when a flag, the environment, `neoc.json`, the trust store or an answer at the prompt allows it.

Because a process inherits its parent's environment, a `neoc` that a script starts (Lute's own tests start `process.execPath()` on a file through `@lute/process`) is allowed what its parent's environment allows, with no neoc-specific hand-over. Zero trust holds: nothing is allowed that the person did not put in a flag, a file or the environment.

## Rationale

Lute has no permissions, so a Lute project that starts child processes cannot pass neoc's flags down itself. The environment is how a person already configures a process tree, and how CI configures a run.

## Related

- Story: [Grant modules with flags](../stories/003-grant-modules-with-flags.md)
- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md)
- Decision: [Deny modules by default, per module](002-deny-modules-by-default.md)
