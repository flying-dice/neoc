# duration.create and duration.nanoseconds take a 32-bit integer

- **What:** in Lute v1.0.0, `duration.create` and `duration.nanoseconds` read their count with `luaL_checkinteger`, which returns a 32-bit `int` in Luau, though the C++ comment says an `int32_t` has too little precision for nanoseconds. A count past 2147483647 is a conversion the C++ leaves undefined: on arm64 (macOS and the Linux image) it saturates at 2147483647, and on x86 it can come out negative and be refused as negative.
- **See it:** `local d = require("@lute/time").duration; print(d.nanoseconds(3e9), d.create(3e9, 0))` prints `2.147483647 2147483647.000000000` on arm64.
- **neoc:** takes the whole 64-bit count (`3.000000000 3000000000.000000000`), which is what the C++ intends and what no script can depend on; the `make-a-duration` feature of `neoc-vm-lute-time` says so, and [story 030](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md) records it.
- **Found:** the per-crate features of `@lute/time`, 2026-12-07, checked with the pinned macOS Lute and Lute's Linux image (arm64).
