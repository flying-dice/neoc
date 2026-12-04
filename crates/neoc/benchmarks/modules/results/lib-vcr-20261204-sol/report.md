# lib:vcr

Original source.

Open a current 64-entry private cassette file and replay its last result with no callback invocation. Guard executes a callback through the off mode. Uses lib:tempfile and std:fs with automatic private file cleanup.

Opening and reading the replay file cost 62 open and 16 read leaf samples. JSON parsing and normal collection followed the file I/O.

Retain replay I/O and parsing. Caching tapes across openings would require an invalidation contract and would weaken the check that an open observes the file then present.

Top exclusive CPU weights across 265 recorded samples were `[unresolved]` 26.4%, `__open` 25.4%, `<serde_json::value::Value as serde_core::de::Deserialize>::deserialize::<&mut serde_json::de::Deserializer<serde_json::read::StrRead>>` 5.3%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +2.10% (5/7), guard +3.21%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | open-and-replay-64-entries | 1,470 | 52.249 | 50.914 | +2.10% |
  | off-calls-through | 61,925 | 1.221 | 1.190 | +3.21% |


The identical-binary control scored stable (open-and-replay-64-entries -1.00%, off-calls-through -3.32%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were `lib:tempfile`, `std:fs`.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-vcr.luau)
