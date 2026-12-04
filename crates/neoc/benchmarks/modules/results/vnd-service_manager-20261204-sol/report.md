# vnd:service_manager

Original source.

List 128 mock services with command descriptors, verifying order and state. Guard reads one known label. Setup checks absent and invalid inputs against the same mock. No operating system service calls.

The mock-list profile included worker waits and Lua string/table construction. The returned service rows must still be materialized into Lua.

Retain the mock and native blocking-manager boundary. The profile does not isolate removable module work without changing how service state is observed.

Top exclusive CPU weights across 551 recorded samples were `__psynch_cvwait` 58.5%, `luaS_newlstr(lua_State*, char const*, unsigned long)` 3.5%, `[unresolved]` 2.5%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +0.56% (5/7), guard +1.53%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | mock-list-128-services | 597 | 171.064 | 170.104 | +0.56% |
  | mock-get-one-service | 7,516 | 13.457 | 13.509 | +1.53% |


The identical-binary control scored stable (mock-list-128-services -0.47%, mock-get-one-service +2.77%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-service_manager.luau)
