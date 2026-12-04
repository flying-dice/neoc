# vnd:rusqlite

Shipped change.

Query 128 three-column rows from a 256-row in-memory database via an already prepared statement. Guard looks up one indexed row and checks a representative value. Setup checks no row and parameter-count errors.

In addition to 12 SQLite execution samples, Lua row table growth shows up directly with seven rehash and five resize CPU leaves.

Allocate each Lua row table for its final distinct non-NULL column count before inserting. Preserve the existing Rust row collection and SQLite lock/statement behavior, binary cells, and NULL omission.

Top exclusive CPU weights across 219 recorded samples were `[unresolved]` 14.8%, `lua_xpush` 5.0%, `sqlite3VdbeExec` 4.7%.

## Paired measurements

- First candidate scored keep, +28.33% (7/7), guard +3.25%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | query-128-rows | 1,351 | 78.134 | 55.847 | +28.33% |
  | query-one-indexed-row | 101,706 | 0.994 | 0.958 | +3.25% |

- First integrated binary scored keep, +26.20% (7/7), guard +4.04%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | query-128-rows | 1,058 | 88.654 | 64.853 | +26.20% |
  | query-one-indexed-row | 88,263 | 1.113 | 1.021 | +4.04% |


The identical-binary control scored stable (query-128-rows +1.48%, query-one-indexed-row -2.80%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-rusqlite.luau)
