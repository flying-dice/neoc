# vnd:hyper

Shipped change.

POST and echo 8 KiB over loopback, checking method, status and body. Guard follows a local redirect and checks the final response. Extra std:net grant. Capped iterations keep baseline socket churn below host limits.

The baseline used a fresh connection for each request. Capped profile showed connect/receive and waits; uncapped control reached the macOS ephemeral-port limit, corroborating socket churn.

Reuse neoc-net’s bounded HTTP pool inside one Luau VM for ordinary requests. Explicit credentials, Cookie, Host, Connection/Upgrade or custom trust roots use the original isolated path. Continue the existing redirect, timeout, bounded body-read and lifecycle mechanisms. The pool is per VM, holds at most 32 idle connections, and only considers an idle connection reusable within 30 seconds.

Top exclusive CPU weights across 45 recorded samples were `__psynch_cvwait` 60.3%, `kevent` 23.5%, `__recvfrom` 5.1%.

## Paired measurements

- First candidate scored keep, +54.13% (7/7), guard +27.35%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | loopback-post-8-kib | 128 | 98.293 | 45.609 | +54.13% |
  | loopback-redirect | 128 | 166.549 | 119.914 | +27.35% |

- First integrated binary before the fixes scored keep, +55.57% (6/7), guard +32.21%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | loopback-post-8-kib | 128 | 102.636 | 45.428 | +55.57% |
  | loopback-redirect | 128 | 179.916 | 127.889 | +32.21% |

- Verified binary scored keep, +57.46% (7/7), guard +26.63%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d4b9728fce72` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | loopback-post-8-kib | 128 | 134.429 | 54.378 | +57.46% |
  | loopback-redirect | 128 | 216.121 | 158.093 | +26.63% |


The identical-binary control scored stable (loopback-post-8-kib -0.42%, loopback-redirect -0.11%). It used a 100 ms calibration target and a cap of 128 iterations per sample. Additional grants were `std:net`.

An earlier uncapped run exhausted socket resources before producing paired samples.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [Comparison before the fixes](final-before-fix.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-hyper.luau)
