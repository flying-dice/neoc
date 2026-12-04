# vnd:sqlx_mysql

Original source.

Read 128 generated rows through a bound recursive CTE on disposable MySQL 8.4, guarding one two-parameter row. Extra std:env grant. Only read-only queries and a loopback endpoint, so no database state or writes are measured.

The MySQL round trip was predominantly worker and socket waits, with isolated active samples in SQLx binary-row decode, read_row and Lua table creation.

Retain the checked prepared execution and typed row conversion. The profile does not show a larger module-local bottleneck.

Top exclusive CPU weights across 548 recorded samples were `__psynch_cvwait` 61.8%, `kevent` 28.4%, `__recvfrom` 0.9%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, -4.97% (1/7), guard -0.99%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | query-128-rows | 144 | 940.014 | 1002.709 | -4.97% |
  | query-one-bound-row | 160 | 575.798 | 513.474 | -0.99% |


The identical-binary control scored stable (query-128-rows -1.57%, query-one-bound-row -4.62%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were `std:env`.

An earlier uncapped run exhausted socket resources before producing paired samples.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-sqlx_mysql.luau)
