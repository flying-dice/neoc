# lib:http

Original source.

Fetch a fixed HTTP/1.1 response over ephemeral loopback and extract selected fields from 512 JSON records. Guard reads the response status and Content-Type using HEAD. A Python 3 standard-library child serves the fixture and exits on EOF; no remote requests.

The target profile shows loopback wait/receive, UTF-8 validation, and the custom JSON discard visitor in selected-field parsing.

Retain the existing selected-field parser. Switching skipped values to serde_json::IgnoredAny would drop required UTF-8, numeric range and nesting validation. The profile does not isolate an equally safe change.

Top exclusive CPU weights across 195 recorded samples were `kevent` 38.5%, `core::str::converts::from_utf8` 11.7%, `<neoc_vm_lib_http::json_fields::Discard as serde_core::de::Deserialize>::deserialize::<&mut serde_json::de::Deserializer<serde_json::read::SliceRead>>` 6.2%.

## Paired measurements

- First candidate has no scored comparison.
- Unchanged-source recheck scored review, -0.86% (3/7), guard -4.43%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | fetch-and-select-fields-from-512-row-json | 1,002 | 99.819 | 100.709 | -0.86% |
  | fetch-loopback-response-headers | 409 | 148.917 | 157.802 | -4.43% |

- First integrated binary scored review, -1.92% (3/7), guard -7.43%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | fetch-and-select-fields-from-512-row-json | 985 | 112.478 | 110.797 | -1.92% |
  | fetch-loopback-response-headers | 616 | 206.365 | 216.914 | -7.43% |


The identical-binary control scored stable (fetch-and-select-fields-from-512-row-json +1.38%, fetch-loopback-response-headers -0.53%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were `std:process`.

[Control](control.json) · [Final comparison](comparison.json) · [Unchanged-source recheck](final-recheck.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-http.luau)
