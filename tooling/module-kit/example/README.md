# kit_example

The smallest module the neoc module kit can build, spec, bench and cover: `require("@kit_example")` gives
`encode_ints(list)`, a list of integers as a compact JSON array, benched against OpenResty's cjson. The kit image's smoke
test (`tooling/module-kit/smoke.sh`) runs every kit command on it.

```luau
local kit_example = require("@kit_example")   -- the alias `kit_example` leads to the built library
assert(kit_example.encode_ints({ 1, 2, 3 }) == "[1,2,3]")
```

It is written as a module repository writes itself
([neoc-module-template](https://github.com/flying-dice/neoc-module-template)): one pin, `neoc-module`, which brings
mlua and mlua-ir; the API as `#[mlua_ir::module("kit_example")] mod api`, then `neoc_module::module!(kit_example, api)`;
the declarations in `types/kit_example.d.luau` generated from it; the spec in `features/` on `neoc-module-spec`; gungraun
unit benches in `benches/units.rs`. `doctor --strict` holds it to the DRY rules, except those it cannot meet by living
inside NeoC's tree: the NeoC crates come by path rather than a git pin, and the repository-level rules (one crate at the
root, the workflows, the skills, the licence files) are NeoC's repository's. No operation is gated: its bench proves the
pipeline, not a performance claim.
