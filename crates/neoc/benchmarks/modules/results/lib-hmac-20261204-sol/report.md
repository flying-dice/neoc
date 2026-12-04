# lib:hmac

Original source.

Target. RFC 4231 SHA-256 MAC of a 28-byte message, 4-byte key and 32-byte tag Guard. RFC 4231 SHA-512 MAC of the same message split across 16-byte and 12-byte updates

SHA-256 hardware compression took 21 samples. The module also spent time in State drop glue (4), State.digest (3), and Bytes argument conversion (3).

For one-shot calls dispatch directly to the typed MAC and consume its state at finalize. Streaming still snapshots live state and verification still uses constant-time comparison.

Top exclusive CPU weights across 194 recorded samples were `[unresolved]` 28.7%, `mach_absolute_time` 12.5%, `sha2::sha256::aarch64_sha2::compress` 11.4%.

## Paired measurements

- First candidate scored review, -1.11% (3/7), guard +2.60%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | sha256-one-shot | 169,210 | 0.644 | 0.640 | -1.11% |
  | sha512-streaming | 47,427 | 2.065 | 2.007 | +2.60% |

- First integrated binary scored review, -2.47% (0/7), guard -1.60%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | sha256-one-shot | 138,331 | 0.759 | 0.829 | -2.47% |
  | sha512-streaming | 46,179 | 2.137 | 2.188 | -1.60% |


The identical-binary control scored stable (sha256-one-shot -0.23%, sha512-streaming -0.44%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-hmac.luau)
