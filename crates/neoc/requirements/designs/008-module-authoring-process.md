---
type: design
---

# neoc module authoring after the Lute pivot

State at 6 December 2026. This reads branch `lute` (decisions 025-032, story 030, the lute-compat skill),
`lute-pr/6-net-vm-luau` (every native `@lute/*` crate), `lute-pr/5-standards` (feature 030, `scripts/lute.sh run scripts/lute-coverage.luau`,
the Lute benchmark harness) and the OpenResty/Go operation matrix in `lute-pr/8` (since set aside: benchmarks are Lute only, question 5). It measures
`the sibling checkout neoc-module-dev-skill` (HEAD `827afa2`) and `the sibling checkout mlua-ir` (HEAD `c5ff8c7`, the rev neoc pins)
against that process. Nothing was changed in any repository.

Legend: **decided** (with its source), **open** (a decision for the user; see E).

---

## A. The process, for any neoc module

### A1. Four kinds of module

| Kind | Required as | Where it lives | Written with | Today |
|---|---|---|---|---|
| Lute's Luau library | `@std/*`, `@batteries/*` | `crates/neoc-vm-lute`, embedded, never edited | Lute's Luau | **decided** (028) |
| Lute-compatible native | `@lute/<m>` | `crates/neoc-vm-lute-native/<m>`, crate `neoc-vm-lute-<m>` | plain mlua via `neoc_vm_core::mlua`, registered with `neoc_vm_core::lute` (`inventory::submit! LuteModule`) | **decided** (story 030, step 2) |
| neoc's own library | `@neoc/<name>` | `crates/neoc-vm-std`, `crates/neoc-vm-lib/<m>` (44 mlua-ir modules) | mlua-ir `#[module]`, reference-first handles | **decided** name and design (029); **done** the rename (story 030 M5, 2026-12-07): `@neoc` is a reserved mount of the resolver, granted as `@neoc/<name>`; the `std:`/`lib:` names are gone |
| Third-party native | **decided** (E1, decision 033) | its own repo from `neoc-module-template`, kit + reusable CI | `neoc-module` (re-exports mlua + mlua-ir), `neoc_module::module!` | found through a `.luaurc` alias or a relative path where a `.luau` would resolve; the bare-name `package.cpath` lookup is retired (NEOC-728) |

Anything else is the script's own Luau (no grant, decision 005).

### A2. Naming and require

- **decided** `require` follows Luau require-by-string as Lute implements it: `./`, `../`, `@self`, aliases from
  `.luaurc`/`.config.luau` (027). Invent no lookup convention of neoc's own (027, the lesson of 006).
- **decided** `@std`, `@lute`, `@batteries` are Lute's; `@neoc` is neoc's (027, 029). No other module may claim them.
- **decided** A Lute native module offers only what is built: an unbuilt function is absent, never a stub (story 030).
- **decided** Lute's C++ is the reference where it differs from Lute's `.luau` definitions (lute-compat worker brief).
- **decided** Each module required by path runs on its own global table over the frozen built-ins (story 030, PR 2).
- **decided** A third-party native library is required through a Luau alias or a relative path and granted by its
  library's name ([decision 033](../decisions/033-native-modules-are-required-through-luau-aliases.md), E1 and E2); the
  bare-name lookup through `package.cpath` is retired (NEOC-728).

## E. Open decisions (batch for the user)

Each would become a NEOC Decision issue assigned to you.

1. **How is a third-party native module required and found after decision 027?**
   (a) Through Luau aliases: the user maps an alias in `.luaurc`/`.config.luau` to a folder (`"simd_json":
   "./native/simd_json"`), and the resolver treats a `.so`/`.dylib` where a `.luau` would resolve as a native module;
   (b) a reserved alias `@native/<name>` searched in neoc-defined folders (project `native/`, `~/.neoc/native`, a
   `NEOC_NATIVE_PATH`); (c) keep Lua 5.1 bare names through `package.cpath` as a neoc-only extension.
   **Recommend (a):** it uses the RFC's own mechanism and invents only "a native library is a module file"; (b)
   invents a search path, (c) keeps what 027 superseded and Lute scripts never write.
2. **What is a third-party native module's grant name?** (a) The library's own name (`simd_json`), as today and as
   design 004's one-name rule has it; (b) the require string as written (`@simd_json`). **Recommend (a):** aliases
   are per-project, so the same library would need different grants; (a) keeps decision 021's name-only grant stable.
3. **Error convention for `@neoc/*` and third-party modules.** (a) Keep fd-build: wrong usage raises, bad content
   returns a typed `(nil, err)` table; (b) raise a typed error table (`kind`, `message`, `__tostring`), so `pcall`
   works as with Lute and kinds stay typed; (c) raise plain strings as Lute does. **Recommend (a)** for now: nothing
   in 025-032 changes it, 029 keeps neoc's own model, and fd-build is the house rule. Choose (b) if you want one
   failure model across `@std` and `@neoc`; then mlua-ir C2a becomes P1 and fd-build's Luau reference changes too.
4. **Wording of wrong-argument errors outside `@lute`.** (a) Luau's form as a string with location, keeping mlua-ir's
   detail (`invalid argument #2 to 'pad' (a whole number from 0 to 4294967295 expected, got -1)`); (b) keep mlua-ir's
   `@neoc/text.pad: argument #2 'width': …` as an error object. **Recommend (a):** one form across built-ins,
   `@lute`, `@neoc` and modules, and a string, as Lute users expect.
5. **Which performance reference gates neoc, beyond Lute?** Story 030 states your bar "no module OpenResty beats" and
   Go as informative, but decision 024 is marked superseded for neoc by 026. (a) Gate against release Lute where Lute
   or `@std` does the task and against OpenResty where it does, both bounds 1.5x/1.1x, Go reported only; (b) Lute
   only, OpenResty reported. **Recommend (a)**, recorded as an amendment to 026, so the kit and the matrix gate the
   same way.
   **Answered (the user, 2026-12-07): Lute only, for now.** neoc is benchmarked against Lute's library and `@lute/*` on a
   release build of Lute; the OpenResty and Go comparisons are removed (story 030, "Decisions made along the way").
6. **Format of generated type definitions.** (a) One Lute-style `<module>.luau` per module, reached by an alias;
   (b) keep the single `declare` file. **Recommend (a):** it works with require-by-string in luau-lsp and matches
   Lute's `definitions/`.
7. **Keep TypeScript declarations as a gate?** (a) Keep generating `.d.ts` but drop it from module gates; (b) keep
   gating; (c) remove. **Recommend (a):** TypeScriptToLua is not a Lute use case; keep the generator for NeoCloud's
   TS users.
8. **Should `@lute/*` crates ever move to mlua-ir?** (a) No: plain mlua, with an export check against Lute's
   definitions; (b) yes, once mlua-ir has C2b, C3, C5. **Recommend (a):** Lute's definitions are the source of truth
   (028's single-source argument), and a generated copy would be a second source.
9. **Do flying-dice's own native modules (`neoc-vnd-*`) get an `@neoc` name?** (a) No, they are third-party modules
   and load by E1; (b) yes, under `@neoc/vnd/<name>`. **Recommend (a):** 029 reserves `@neoc` for what ships in the
   binary.
10. **When do external modules move?** (a) After `lute` merges and v0.3.0 is cut (D step 7), all at once; (b) a kit
    built from `lute` now. **Recommend (a):** the skill only documents commands that ran in a published kit, and a
    kit from a moving branch would make module CI churn.

## Related

- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md) (module alignment track M1-M8)
- Decision: [Native modules are required through Luau aliases](../decisions/033-native-modules-are-required-through-luau-aliases.md)
- Decision: [neoc's own and third-party modules keep fd-build's error model](../decisions/034-neoc-modules-keep-fd-builds-error-model.md)
- Decision: [Type definitions are one `.luau` file per module](../decisions/035-type-definitions-are-one-luau-file-per-module.md)
- Decision: [External modules move to the new process after `lute` lands, as v0.3.0](../decisions/036-external-modules-move-after-lute-lands-as-v0-3-0.md)
