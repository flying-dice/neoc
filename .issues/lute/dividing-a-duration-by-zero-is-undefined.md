# Dividing a duration by zero converts infinity to an integer

- **What:** in Lute v1.0.0, `duration__div` (`lute/time/src/time.cpp`) passes `nanoseconds / factor` to `getTimespecFromNanoseconds(int64_t)`. With a factor of zero the quotient is infinite, and converting infinity to `int64_t` is undefined in C++. On arm64 it saturates to the largest count; on x86-64 it can give the smallest, which Lute's clamp then turns into `0.000000000`.
- **See it:** `local d = require("@lute/time").duration; print(d.seconds(1) / 0)` prints `9223372036.854775808` on arm64 (macOS and Lute's Linux image): a positive-infinite quotient. neoc saturates that case to the same value; a NaN quotient (`d.seconds(0) / 0`) or division by `-0.0` gives `0.000000000` in neoc.
- **neoc:** gives the saturated answer on every system (Rust's `as` conversion saturates); the `calculate-with-durations` feature pins it as `@neoc-only`, and [story 030](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md) records it.
- **Found:** Codex review of the `@lute/time` per-crate features, 2026-12-07.
