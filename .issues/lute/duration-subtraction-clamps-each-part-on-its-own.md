# Duration subtraction clamps each part on its own

- **What:** in Lute v1.0.0, `Duration - Duration` raises the seconds and the nanoseconds to zero separately (`duration__sub` in `lute/time/src/time.cpp`), so a result that goes below zero keeps a positive fraction instead of being zero. `*` and `/` clamp the same way.
- **See it:** `local d = require("@lute/time").duration; print(d.milliseconds(1200) - d.milliseconds(2100))` prints `0.100000000` (not `0.000000000`); `d.seconds(1) - d.milliseconds(1500)` prints `0.500000000`.
- **neoc:** keeps Lute's answer, since a script that depends on it must run unchanged; the `calculate-with-durations` feature of `neoc-vm-lute-time` says so, and [story 030](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md) records it.
- **Found:** the per-crate features of `@lute/time`, 2026-12-07, checked with the pinned macOS Lute and Lute's Linux image.
