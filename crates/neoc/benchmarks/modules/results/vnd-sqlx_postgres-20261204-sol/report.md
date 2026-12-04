# vnd:sqlx_postgres

Original source.

Read 128 generated rows through a bound generate_series statement on disposable PostgreSQL 17, guarding one two-parameter row. Extra std:env grant. Read-only queries and loopback endpoint.

The PostgreSQL round trip was predominantly worker and socket waits. Active leaves were spread across SQLx stream decode and Lua map conversion.

Retain parameter binding and width-aware row conversion. An alternative decoder is unsupported by the measured bottleneck and could change typed error behavior.

Top exclusive CPU weights across 570 recorded samples were `__psynch_cvwait` 55.8%, `kevent` 35.0%, `[unresolved]` 0.8%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +10.52% (5/7), guard -1.12%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | query-128-rows | 133 | 877.444 | 789.925 | +10.52% |
  | query-one-bound-row | 239 | 412.547 | 415.736 | -1.12% |


The identical-binary control scored stable (query-128-rows -2.17%, query-one-bound-row +1.50%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were `std:env`.

An earlier uncapped run exhausted socket resources before producing paired samples.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-sqlx_postgres.luau)
