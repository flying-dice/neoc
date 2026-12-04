# vnd:serde_yaml

Original source.

Decode a 96-record YAML block document with booleans and nested flow lists. Guard decodes 32 aliases in a flow list and verifies alias expansion. Setup checks syntax error and null.

Most actionable frames are inside the upstream lexer, reader, and YAML document loader, with 11 token-fetch, nine buffer-update and eight scalar-token leaf samples.

Retain the upstream YAML parse. The same loader supplies flow structure, aliases, syntax diagnostics and the module's input limits; there was no profiled duplicate parsing to remove.

Top exclusive CPU weights across 198 recorded samples were `[unresolved]` 34.1%, `unsafe_libyaml::scanner::yaml_parser_fetch_more_tokens` 5.1%, `unsafe_libyaml::scanner::yaml_parser_fetch_plain_scalar` 4.8%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, -1.52% (3/7), guard -2.64%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | decode-block-jobs | 383 | 261.596 | 268.821 | -1.52% |
  | decode-flow-aliases | 6,032 | 19.758 | 20.004 | -2.64% |


The identical-binary control scored stable (decode-block-jobs +0.59%, decode-flow-aliases +3.85%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-serde_yaml.luau)
