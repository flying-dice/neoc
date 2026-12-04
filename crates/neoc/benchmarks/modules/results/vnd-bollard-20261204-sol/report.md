# vnd:bollard

Original source.

Decode a deterministic Docker list response with 64 summaries, guarding single-container inspection and the absent result. Local vnd:hyper peer plus std:net supply a disposable stand-in for Docker API response shapes. No real daemon calls or throughput claims.

The capped local profile included connection syscalls and JSON decode and Lua serialization, with only two leaves each for connect and serde JSON strings. Uncapped controls exhausted the macOS ephemeral port range.

Retain the existing Docker client binding. The profile does not isolate an avoidable conversion, and transport behavior for the stand-in does not establish what to change for a real daemon.

Top exclusive CPU weights across 69 recorded samples were `__psynch_cvwait` 72.2%, `<serde_json::read::SliceRead as serde_json::read::Read>::parse_str` 3.8%, `kevent` 3.7%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, -2.48% (3/7), guard +2.78%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | list-64-container-responses | 128 | 186.246 | 185.706 | -2.48% |
  | inspect-one-container-response | 128 | 103.448 | 100.567 | +2.78% |


The identical-binary control scored stable (list-64-container-responses +1.73%, inspect-one-container-response -2.25%). It used a 100 ms calibration target and a cap of 128 iterations per sample. Additional grants were `vnd:hyper`, `std:net`.

An earlier uncapped run exhausted socket resources before producing paired samples.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-bollard.luau)
