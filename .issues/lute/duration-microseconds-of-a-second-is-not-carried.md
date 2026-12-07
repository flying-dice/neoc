# duration.microseconds(1000000) is not carried into a second

- **What:** in Lute v1.0.0, `duration.microseconds(n)` splits `n` into seconds and a fraction only when `n > 1e6` (`lua_microseconds`), so exactly one second of microseconds leaves 1000000000 nanoseconds in the nanosecond part and no seconds.
- **See it:** `local d = require("@lute/time").duration; local one = d.microseconds(1000000); print(one, one:toSeconds(), one == d.seconds(1))` prints `0.1000000000 1 false`.
- **neoc:** keeps Lute's answer, since a script that depends on it must run unchanged; the `make-a-duration` feature of `neoc-vm-lute-time` says so, and [story 030](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md) records it.
- **Found:** the per-crate features of `@lute/time`, 2026-12-07, checked with the pinned macOS Lute and Lute's Linux image.
