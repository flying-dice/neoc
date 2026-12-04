# vnd:sysinfo

Shipped change.

Read the full current process snapshot and check its captured size and endpoint PIDs. Guard one lookup by its captured PID. This reads an existing snapshot; process count varies by host, and the workload never refreshes, binds or signals an external process.

Full-handle stable sorting contributed 17 named sort leaves alongside eight memmove leaves. PIDs are already unique within each snapshot.

Sort lightweight references by PID before creating Process handles. Keep the same lock, sorted order, copied names, identity/generation and per-handle state. Assert increasing PIDs in the existing Lua contract check.

Top exclusive CPU weights across 234 recorded samples were `[unresolved]` 18.1%, `<core::str::lossy::Utf8Chunks as core::iter::traits::iterator::Iterator>::next` 8.0%, `core::slice::sort::stable::quicksort::quicksort::<neoc_vm_vnd_sysinfo::sysinfo::Process, <[neoc_vm_vnd_sysinfo::sysinfo::Process]>::sort_by_key<u32, <neoc_vm_vnd_sysinfo::sysinfo::System>::processes::{closure#1}>::{closure#0}>` 4.6%.

## Paired measurements

- First candidate scored keep, +9.86% (6/7), guard -3.77%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | read-process-snapshot | 284 | 347.578 | 314.365 | +9.86% |
  | read-one-process | 122,482 | 0.538 | 0.550 | -3.77% |

- First integrated binary scored keep, +11.51% (7/7), guard -1.65%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | read-process-snapshot | 431 | 241.308 | 221.175 | +11.51% |
  | read-one-process | 194,782 | 0.593 | 0.603 | -1.65% |


The identical-binary control scored stable (read-process-snapshot -2.31%, read-one-process -1.97%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-sysinfo.luau)
