# vnd:testcontainers_modules

Original source, final score unavailable.

Start a private cached alpine:3.20 container, wait for its stdout readiness message, check its host, and stop it. Guard checks one published port on a second private container. The test touches only its own Docker containers and reports the local daemon environment.

One measured start/wait/stop took 410 ms and its port-mapping guard 350 ms on the local Docker daemon. The initial identical-binary control exceeded the noise threshold.

Retain container lifecycle. The workload includes daemon startup and shutdown, and setup or option validation does not substitute for a stable lifecycle benchmark.

Top exclusive CPU weights across 189 recorded samples were `__psynch_cvwait` 56.0%, `kevent` 38.9%, `__recvfrom` 0.9%.

## Paired measurements

- First candidate has no scored comparison.
- Final comparison has no scored comparison.

The identical-binary control scored noisy (start-ready-stop-alpine +7.38%, start-ready-stop-with-port -0.82%). It used a 2000 ms calibration target and a cap of 8 iterations per sample. Additional grants were none.

Archived 1 earlier scored control attempt(s).

[Control](control.json) · [control-attempt1](control-attempt1.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-testcontainers_modules.luau)
