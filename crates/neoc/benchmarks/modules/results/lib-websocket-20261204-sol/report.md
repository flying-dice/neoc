# lib:websocket

Original source.

Send and receive an 8 KiB binary frame over one warm loopback WebSocket. Guard checks a small UTF-8 text frame. A Python 3 standard-library child provides a local echo peer through std:process. This measures the client round trip with that peer, without external network or server-throughput claims.

The persistent binary echo profile was mostly waits, including 168 kevent leaves. Active samples included nine receives, seven sends and four memmoves, with no isolated binding CPU hotspot.

Retain socket send, receive and lifecycle behavior. The profile does not support a change to queues, cancellation or frame ownership.

Top exclusive CPU weights across 558 recorded samples were `__psynch_cvwait` 48.3%, `kevent` 39.9%, `__recvfrom` 2.4%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +4.93% (7/7), guard -0.30%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | persistent-binary-echo-8-kib | 1,498 | 55.772 | 52.166 | +4.93% |
  | persistent-unicode-text-echo | 3,359 | 31.095 | 29.716 | -0.30% |


The identical-binary control scored stable (persistent-binary-echo-8-kib +1.00%, persistent-unicode-text-echo +3.34%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were `std:process`.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-websocket.luau)
