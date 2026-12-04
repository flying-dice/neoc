# std:net

Shipped change.

Bind an ephemeral loopback listener outside the target, then obtain its address. Guard attempts to bind the occupied address and checks addr_in_use. This module exposes binding/address lookup in Luau; accepting or transferring traffic is delegated to consumers.

33 CPU leaf samples ran getsockname for repeated reads of the same listener address.

Cache only successful local addresses with the socket under its existing lock. A closed slot still returns the same typed error and releases the port synchronously.

Top exclusive CPU weights across 114 recorded samples were `__getsockname` 32.4%, `[unresolved]` 17.4%, `mach_absolute_time` 6.8%.

## Paired measurements

- First candidate scored keep, +33.59% (7/7), guard -2.12%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | listener-address | 155,871 | 0.639 | 0.422 | +33.59% |
  | bind-occupied-loopback-port | 9,966 | 10.559 | 10.692 | -2.12% |

- First integrated binary scored keep, +35.99% (7/7), guard +2.18%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | listener-address | 157,446 | 0.640 | 0.412 | +35.99% |
  | bind-occupied-loopback-port | 8,599 | 11.454 | 11.296 | +2.18% |


The identical-binary control scored stable (listener-address +3.46%, bind-occupied-loopback-port +3.62%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/std-net.luau)
