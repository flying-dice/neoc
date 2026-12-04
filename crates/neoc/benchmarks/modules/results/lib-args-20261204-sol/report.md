# lib:args

Original source.

Parse one subcommand with 22 options, repeated short-option values, overrides and defaults. Guard checks help for a one-option tool.

The profile distributes work among moving/copying argument data, Luau table conversion, UTF-8 checks and formatting in a normal clap parse.

Retain parsing the supplied config on each call. Lua tables can mutate in place, so identity-based caching of parser configuration would be incorrect.

Top exclusive CPU weights across 190 recorded samples were `[unresolved]` 26.6%, `_platform_memmove` 6.3%, `_platform_memcmp` 4.3%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +0.70% (4/7), guard +0.92%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | parse-subcommand-with-22-options | 792 | 95.755 | 95.964 | +0.70% |
  | render-simple-help | 12,091 | 8.013 | 7.950 | +0.92% |


The identical-binary control scored stable (parse-subcommand-with-22-options -0.91%, render-simple-help +3.03%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-args.luau)
