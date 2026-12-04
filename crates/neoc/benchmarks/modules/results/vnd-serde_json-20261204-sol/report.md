# vnd:serde_json

Original source.

Decode a 128-record JSON array and check representative IDs and nested tags. Guard encodes the same 128 records and checks exact compact bytes. Setup checks syntax location and null.

Parsing the JSON tree dominates: leaf samples include 20 serde_json Value deserializations, 14 UTF-8 checks and nine IndexMap insertions.

Retain serde_json's parser and required mutable lib:json document representation. The compact encoder is a guard, so this profile does not justify selecting encoder-only changes.

Top exclusive CPU weights across 197 recorded samples were `[unresolved]` 40.5%, `<serde_json::value::Value as serde_core::de::Deserialize>::deserialize::<&mut serde_json::de::Deserializer<serde_json::read::SliceRead>>` 10.8%, `core::str::converts::from_utf8` 7.4%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, -1.18% (2/7), guard +1.41%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | decode-128-jobs | 1,848 | 52.324 | 53.532 | -1.18% |
  | encode-128-jobs | 597 | 181.811 | 179.854 | +1.41% |


The identical-binary control scored stable (decode-128-jobs +0.56%, encode-128-jobs -2.04%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-serde_json.luau)
