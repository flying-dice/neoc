# vnd:jsonschema

Original source.

Validate a 64-job object against a precompiled schema with integer, regex, array uniqueness and extra-property constraints. Guard checks the three errors from one invalid record.

The baseline target spends substantial time reading nested Luau tables into the plain JSON value required by the upstream compiled validator: Lua push/get/ref operations and serde map/sequence conversion dominate the hot leaves.

Retain required conversion and validation. Caching validation by Lua table identity would be stale after mutation; bypassing the converter would require replicating accepted value types and recursion/error rules.

Top exclusive CPU weights across 192 recorded samples were `[unresolved]` 22.5%, `<mlua::types::value_ref::ValueRef as core::ops::drop::Drop>::drop` 4.5%, `lua_xpush` 4.3%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +0.91% (4/7), guard -0.10%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | validate-64-jobs | 1,575 | 65.616 | 63.545 | +0.91% |
  | collect-violations | 1,422 | 70.751 | 71.205 | -0.10% |


The identical-binary control scored stable (validate-64-jobs +0.82%, collect-violations -2.52%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-jsonschema.luau)
