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
| Third-party native | **open** (E1) | its own repo from `neoc-module-template`, kit + reusable CI | `neoc-module` (re-exports mlua + mlua-ir), `neoc_module::module!` | built on `package.cpath` + `require("<name>")`, which 027 removed for path names |

Anything else is the script's own Luau (no grant, decision 005).

### A2. Naming and require

- **decided** `require` follows Luau require-by-string as Lute implements it: `./`, `../`, `@self`, aliases from
  `.luaurc`/`.config.luau` (027). Invent no lookup convention of neoc's own (027, the lesson of 006).
- **decided** `@std`, `@lute`, `@batteries` are Lute's; `@neoc` is neoc's (027, 029). No other module may claim them.
- **decided** A Lute native module offers only what is built: an unbuilt function is absent, never a stub (story 030).
- **decided** Lute's C++ is the reference where it differs from Lute's `.luau` definitions (lute-compat worker brief).
- **decided** Each module required by path runs on its own global table over the frozen built-ins (story 030, PR 2).
- **open** How a third-party native library is required and found now that `package.cpath` no longer decides
  (E1), and what name its grant uses (E2). Today bare names still reach the Lua 5.1 loaders on the branch (story 030:
  "modules found by name keep sharing the script's globals"), so the old path works by accident, not by decision.
- **open** Whether flying-dice's own `neoc-vnd-*` modules get a name under `@neoc` (E9; recommendation: no).

### A3. Grants

- **decided** Deny by default, one grant per module (002, 031). A grant trusts everything the module can do; say so
  in the module's README and guide, as for `@lute/process` (031).
- **decided** `@lute/<m>` is asked of the engine's `RequirePolicy` as `@lute/<m>` when it loads; Lute's pure-Luau
  library and a script's own files need none (story 030).
- **decided** `NEOC_ALLOW` says what `--allow` says and is combined with flags, `neoc.json`, the trust store and the
  prompt; no variable for `-A` (030, story 030 PR 3). Tests and child processes take grants from it.
- **decided** Native grants record the name only, never a file hash (021).
- **decided** `@neoc/<name>` grant spelling follows from the require string (`@neoc/fs`, story 030 M5); confirm with E2
  for third parties so all three kinds read alike.

### A4. API conventions

| Convention | `@lute/*` | `@neoc/*` | Third-party |
|---|---|---|---|
| Shape of the API | exactly Lute's (025, 026) | reference-first: containers stay in Rust, scripts hold handles; scalars as Luau values (029) | the module's own; reference-first where payloads are large (029 by analogy) |
| Content/I/O failure | raise a plain string, as libuv/Lute word it (`neoc_vm_core::lute::function`, `LuteError::Plain`) — **decided** (story 030, PR 2) | **open** (E3): returned typed `(nil, err)` today (fd-build) | **open** (E3), same rule as `@neoc` |
| Wrong argument | raise a string with Luau's location, `invalid argument #n to 'f' (string expected, got nil)` (`LuteError::Located`) — **decided** | **open** (E4): mlua-ir's `@neoc/x.f: argument #2 'w': expected …`, raised as an mlua error object, not a string | **open** (E4) |
| A call that waits | yields the thread to the scheduler (`neoc_vm_core::lute::async_function`), Lute's `task` order; inside a script's own coroutine it yields to the resumer — **decided** (025, step 8) | async fn made by the host (mlua-ir `Host::async_function`, which neoc implements with `lifecycle::async_function`; a stream's `next`/`items` too, mlua-ir 22c03a3; a pending `next` keeps none of its extra arguments, f54e066) — **done** (M3) | **pending**: a loaded native module links its own mlua-ir and installs no neoc host, so its streams still use mlua's default constructor (a later module-track slice) |
| Binary data | `buffer` (Lute: `crypto.digest(…): buffer`, input `string \| buffer`) — **decided** | **open** in practice: `mlua_ir::Bytes` is string-only (C1); recommend `buffer` out, `string \| buffer` in | as `@neoc` |
| Between models | — | where `@neoc` and `@std` overlap, convert exactly (029) | — |
| Limits | | depth 127 (`neoc_module::MAX_DEPTH`), bound what a caller can grow, self-containing tables fail | same |

Implementation rules, all **decided**: new crates depend on `neoc_vm_core::mlua` (or `neoc_module::mlua`), never on
`mlua` directly (`deny.toml`, kit `one-pin`); no `unsafe` outside a documented FFI crate (`neoc-vm-lute-luau` is the one
exception: one documented line); no `unwrap`/`expect`/`panic` (workspace clippy); never `create_async_function` or
`add_async_method` directly (clippy `disallowed-methods`); `luau.load` takes only in-process compile results (015).

### A5. Typing and generated definitions

- **decided** Every surface fully typed, types read from code, never hand-written strings (fd-build).
- **decided** `@lute/*` crates are plain mlua and stay out of mlua-ir's schema and codegen (story 030): their types
  are Lute's own `definitions/*.luau`. Gap: nothing checks a crate's exports against those definitions.
- **decided** `@neoc/*` and third-party types are generated by mlua-ir and checked for drift (kit `types.feature`,
  `module!`'s declarations test).
- **open** (E6) The format: mlua-ir writes one `declare` file with an overloaded `require("std:fs")`, which luau-lsp
  cannot attach to `require("@neoc/fs")`. Lute ships one module-style file per module (`definitions/time.luau`:
  stub functions, `export type Duration = setmetatable<Frozen, {...}>`) reached by an alias in `.luaurc`.
- **decided** No Luau type checker in neoc for now (032); luau-lsp in CI remains the checker for definitions.

### A6. Gates

| Gate | Applies to | Command / rule | Status |
|---|---|---|---|
| Requirements first | all | story + verifiable criteria (fd-plan vault; module repos: the story heads each `.feature`), decisions to Jira as NEOC Decision issues | **decided** (CLAUDE.md, memory) |
| Gherkin, black box | all | features against the built artifact: `cargo test -p neoc --test features` in-tree; `kit spec` in module repos | **decided** (fd-build) |
| Lute's own tests | `@lute/*` | `scripts/lute.sh run scripts/lute-tests.luau --at-least "$(cat scripts/lute-tests.floor)"` (the pinned Lute runs it), floor only rises; feature 030 compares stdout/stderr with Lute's image | **decided** (026, lute-compat) |
| Coverage, two gates at 100% lines | all | in-tree Lute: `scripts/lute.sh run scripts/lute-coverage.luau` (white + black); module repos: `kit coverage-units`, `kit spec --coverage` | **decided** (fd-build); `lute-coverage.luau` lists only 8 packages (no `task`, `net`, `vm`, `luau`) |
| Performance, fail >1.5x, warn >1.1x | all | reference by kind, below | partly **decided** |
| Rust | all | `cargo fmt --check`, `cargo clippy -p <crate> --all-targets -- -D warnings`, `cargo test -p <crate>`, `cargo deny check`; targeted tests only | **decided** |
| Docs and journal | user-visible change | `_docs/<concept>/neoc.md`, `neocloud.md`, journal entry for findings | **decided** (CLAUDE.md) |

Performance references:

- **decided** neoc against a **release build** of Lute v1.0.0, paired on one machine (026; story 030: the published
  arm64 image is unoptimised): `crates/neoc/benchmarks/lute/bench.sh`. Applies to every `@lute/*` and `@std/*` path.
- **decided** OpenResty stays NeoCloud's reference (026). Story 030 also states the user's bar for neoc "no module
  OpenResty beats", with Go informative, but decision 024 is marked superseded for neoc: **open** (E5).
- **open** (E5) Which reference gates an `@neoc/*` or third-party module: Lute where Lute (or `@std` Luau on Lute) does
  the same task, OpenResty where it does, both where both do.
- **decided** Decide on instruction counts; wall-clock ratios from Docker Desktop are local evidence, labelled so.

### A7. Review and pull requests

- **decided** In-tree Lute work: local pull requests `lute-pr/<n>-<slug>` from `lute`, one worker per step in its own
  worktree, coordinator re-runs the scoreboard, one review per PR by Codex (`--sandbox read-only`) and a Claude
  reviewer with fd-review, given the branch and story 030 (never the builder's summary), `merge --no-ff` (lute-compat).
- **decided** Self-review with fd-review before asking for review (fd-build); commits as `fd-shockwave-bot` only when
  asked.
- **decided** Module repos: GitHub PRs gated by NeoC's reusable `native-module-ci.yml` (`doctor --strict` first).
- **open** Not decided where `@neoc/*` work runs (develop PRs or the `lute` branch) until `lute` merges; recommend the
  lute-compat loop for the rename, because it touches the resolver and every module.

---

## B. Gaps in neoc-module-dev-skill

| Section | What is now wrong, missing or obsolete | Proposed change |
|---|---|---|
| Front matter, intro (SKILL.md 1-15), README | "a vnd crate shipped as a library neoc loads with `require`", `neoc-<name>.so` on `LUA_CPATH`, `require("<name>")`: obsolete under 027 | Describe the module kinds (A1); this skill covers third-party native modules; point `@lute/*` work to lute-compat and `@neoc/*` to the neoc vault. Rewrite loading once E1 is decided |
| "Keep only what is the module's own" | Holds. `module!` writes `luaopen_<name>` + `neoc_module_abi` for the cpath loader; this changes with E1 | Keep; update the entry description with E1 |
| "Pin one NeoC version" | Pins `v0.2.0`, which predates the pivot; edge follows `develop`, which does not have `lute` yet, so no kit has Lute semantics | Say so; move to the first post-pivot release (D step 5) |
| "Use the module kit" | Done for the benchmark and the names (M7): `kit bench` takes `kind = "lute"` references (the pinned Lute v1.0.0 release binary; the published arm64 binaries are refused as unoptimised and CI reports Lute NOT MEASURED there), the harness is told its runtime, and `kit doctor` refuses reserved names and `@` grants that are not built-ins of its neoc. Still open: `kind = "go"`, grants through `NEOC_ALLOW` in the spec (030), loading per E1; `neoc-kit` is Python (port to Luau after v0.3.0, story 030) | `kind = "go"` (informative), spec grants through `NEOC_ALLOW` (030), loading per E1 |
| "Change a module" steps 1-5 | Starts at `features/`; no requirements-first step, no performance criterion naming its reference, no fd-review self-review, no decision recording, no docs | Step 0: story and criteria (fd-plan), including "at most 1.5x <reference>"; step 4b: fd-review; step 5: report plus decisions to Jira |
| Done criteria | "gated bench ratio over `max_ratio` (1.5) on Linux CI" against OpenResty only | Keep bounds; reference per E5 |
| module.md layout | `types/<name>.d.luau` (a `declare` file) | Per E6: `types/<name>.luau`, Lute-style, plus the `.luaurc` alias a user adds |
| module.md "The API is an mlua-ir module" | `#[mlua_ir::module("simd_json")]` fine; errors documented as `mlua::Result<Result<T, E>>` = `nil, err`; argument errors in mlua-ir's wording | Rewrite after E3/E4; document Lute-like defaults if chosen |
| module.md `Bytes` | "`mlua_ir::Bytes` for text that may not be UTF-8" (string only) | After C1: accept `string \| buffer`, return `buffer` for binary results, as Lute does |
| module.md async | Nothing on waits | Add: a call that waits is `async fn` and yields; never block the thread; the scheduler runs others in Lute's order; never call mlua's async constructors (C4) |
| module.md Conventions "One name" | `require("<name>")`, `LUA_CPATH=/install/neoc-?.so`, grant = `[lib]` name | Rewrite per E1/E2; keep the one-identifier rule (design 004) if E2 keeps it |
| module.md "Arrays" | `neoc.array_metatable` marker is neoc's convention | Keep for `@neoc`; add: where the module overlaps `@std/json`, convert exactly to Lute's representation (029) |
| spec.md story set | Fine | Add a scenario per criterion that compares with Lute where an overlapping `@std` API exists (feature 030 pattern) |
| spec.md generic steps | `Then I get nil and a message` assumes returned errors; `Then the call raises "..."` matches substrings of an mlua error object | Follow E3; add `Then the call raises the string "..."` (Lute style compares exact strings) |
| spec.md standard `require.feature` | "installed on LUA_CPATH", "lists the paths it tried" | Rewrite for require-by-string loading (E1); add a scenario granted through `NEOC_ALLOW` |
| coverage.md | Holds | Add: lines only an unhandled Lute-style raise reaches still count; no change to the gates |
| performance.md "Workloads, defined once" | `bench.lua` does `require("workloads")`, a bare name, which 027 removes from require-by-string; "plain Lua that runs under neoc and LuaJIT" | `require("./workloads")` on the neoc and Lute sides (the harness keeps LuaJIT's bare name); workloads run on Lute too |
| performance.md "The module in neoc" | References OpenResty/plain Lua only | Add the Lute and Go kinds and when each gates (E5) |
| ci.md pins and `performance` DRY rule | v0.2.0 everywhere; "no reference gating an operation" counts OpenResty kinds only; release ships `types/<name>.d.luau` | Bump with D step 5; let `lute` gate; ship the E6 file |
| executable-specs vs fd-build | Already moved to fd-build (`827afa2`); no reference left | None. (neoc's working tree has an untracked `.agents/skills/executable-specs/`; tidy it separately) |
| Missing: grants | Nothing says what a grant trusts | Add: the README states what the grant lets a script do (031) |
| Missing: Lute compatibility | Nothing on `@lute`/`@std` overlap or `buffer` | Add a short "Behave like Lute where Lute has the API" section |

---

## C. Gaps in mlua-ir

Breaking changes are acceptable: neoc pins a rev and owes no compatibility before its first release (022). Priority:
P1 blocks the new process, P2 needed for Lute-flavoured or migrated APIs, P3 tidy-up.

| # | Gap and evidence | Change and API shape | Breaks | Pri |
|---|---|---|---|---|
| C1 | **`buffer`.** `bytes.rs`: `Bytes` accepts only `Value::String`, returns a string, declared `string`; `Ty` has no buffer. Lute's crypto takes `string \| buffer` and returns `buffer`; neoc's `@lute/crypto` builds buffers by hand (16 sites) | `Bytes: FromLuaArg` accepts string or buffer (declared `string \| buffer`); new `mlua_ir::Buffer(Vec<u8>)` returned as a Luau buffer (`lua.create_buffer`), declared `buffer`; `Ty::Buffer`; Luau gen `buffer`, TS gen a declared `buffer` type | Schema consumers and exhaustive `Ty` matches; declared type of `Bytes` args widens | P1 |
| C2 | **Raised errors reach scripts as userdata.** `error.rs::raised()` returns `mlua::Error::external(RaisedError)`; mlua pushes that as an error object (lute.rs: "an `mlua::Error` would reach the script as an error object"), so `Raise<E>` is neither Lute's string nor fd-build's table, and `Caught::of` depends on it. No plain-string mode exists | (a) `Raise<E>` raises the same table a returned `E` is (`error(tbl, 0)` through a Luau trampoline, as neoc's `RAISE` does); `Caught::of` reads the table back. (b) `RaiseText<E>`: raises `E`'s `Display` as a plain string, optionally after the caller's position (`LuteError::Located` semantics), declared via `raises` | (a) changes `Caught`/`Raised` and 20 `Raise<` uses in neoc; (b) additive | P1 if E3 picks raising; else (a) P2 |
| C3 | **Argument errors.** `runtime.rs::arg` raises `op: argument #i 'name': reason` as an mlua runtime error (error object). Lute and Luau's built-ins raise `invalid argument #i to 'f' (T expected, got U)` with the caller's location, a string; nine `@lute` crates re-implement it (21 sites) | A per-module style: `#[mlua_ir::module("@neoc/text", errors = "luau")]` formats Luau's message (keeping mlua-ir's detail inside the parentheses: `a whole number from 0 to 4294967295 expected, got -1`) and raises it as a string with the location; default per E4 | Message text and `typeof(e)` change | P1 (after E4) |
| C4 | **Async built against the script's globals.** Macros call `lua.create_async_function` (function.rs:161) and `methods.add_async_method` (object.rs:105). mlua 0.12.2 builds each wrapper with `lua.try_globals()?.get("coroutine").get("yield")` (state/raw.rs:1619), and in a read-only neoc engine `globals()` is the script's own table (engine.rs `make_read_only`: `set_globals(own)`), so a script that sets `coroutine = nil` or a fake `yield` before a module's first use breaks or hijacks it; userdata metatables are built lazily, at first push. It also bypasses neoc's leaf rule (clippy cannot see inside the dependency). `Host::wrap` gets no `&Lua`, so a host cannot do Lute's yield-to-resumer (`scheduler::nested`) | `Host::async_function(&self, lua: &Lua, call: &Call, f: AsyncBody) -> mlua::Result<Function>`, defaulting to today's behaviour; `#[object]` puts async methods in an `__index` table built with `add_meta_field_with` from host-built functions (the pattern `@lute/time` uses); `Host::wrap(&self, lua: &Lua, call, body)`. Report upstream: mlua should take `yield` from a registry copy, not `globals()`. Note: neoc's own `lifecycle::async_function` also calls `create_async_function`; the fix you mention for functions is not on `lute-pr/6`, so check both | `Host` signature (one implementor: neoc-vm-core/host.rs) | P1 — done in M2/M3 (mlua-ir 68e9248, 22c03a3, f54e066) |
| C5 | **Lute-shaped values mlua-ir cannot express** (why `@lute` uses plain mlua): operators (`Duration` `__add/__sub/__mul/__div/__eq/__lt/__le`, time crate 112-150); `setmetatable<Frozen, {read __index …}>` types and `read` fields; a chosen `__type` (`"duration"`; object.rs:160 always writes the Rust name); a locked `__metatable` string; unions with primitive members (`string \| buffer`, function-or-thread for `task.spawn`); generic named types (`Hash<any>`); multiple signatures | `#[meta(add)]`…`#[meta(le)]`, `#[meta(len)]`, `#[meta(call)]` on `#[object]` methods, typed and generated as the metatable type; `#[object(type_name = "duration", locked = "...")]`; `Ty::Union` members for `Buffer`, `Thread`, `Function`; `#[overload]` | Additive | P2 (P3 if E8 keeps `@lute` in plain mlua) |
| C6 | **`@neoc/<m>` names.** registry.rs:43 and gen common.rs:7 replace `: . - /` but not `@`: `@neoc/fs` gives type `@neoc_fs_FsError`, an invalid identifier; `op` would read `@neoc/fs.read` (fine) | Strip a leading `@` in type prefixes (`neoc_fs_FsError`), or unprefix inside per-module files (C7) | Type names in generated files | P1 (blocks 029's rename) |
| C7 | **Definitions in Lute's style.** `mlua-ir-gen/src/luau.rs` writes one file of `declare`s and an overloaded `require` keyed by `"std:fs"`; luau-lsp resolves `require("@neoc/fs")` through aliases to files, as Lute's `definitions/` + `.luaurc` (`"lute": "./definitions"`) | New generator: one `<module>.luau` per module (stub functions `error("not implemented")`, `export type` short names, `return` the table), plus the alias line; keep the `declare` mode behind an option until neoc's codegen moves; `module!`'s drift test compares the new file | neoc `bun run codegen`, template `types/`, kit release | P1 (after E6) |
| C8 | `.d.ts` / TypeScriptToLua | Keep generator; drop from module gates if E7 says so | none | P3 |
| C9 | `runtime::install` sets a global `require` by name, contrary to require-by-string | Mark test/demo-only (`#[doc(hidden)]` or `cfg(test)` feature) | demo only | P3 |

No change needed: `Live`/`Unknown` (reference-first handles, 029), `Null`, `Stream` (neoc-only, fine for `@neoc`),
options tables, validation, the re-export lookup.

---

## D. Order of work

Small slices; each ends green on its own gates and is reviewed once.

| # | Slice | Repo | Depends on |
|---|---|---|---|
| 1 | User answers E1-E9 (batch below); record each as a decision (vault + NEOC Decision issue); update design 004, stories 010, 018, 028, 029 to require-by-string | neoc | — |
| 2 | mlua-ir: C6 (`@` names), C1 (`buffer`), C4 (host-built async, `&Lua` in `wrap`); file the mlua upstream issue | mlua-ir | — (independent of E) |
| 3 | neoc: bump the mlua-ir rev; neoc-vm-core host implements `Host::async_function` against the original built-ins; regression feature "a script that shadows `coroutine` still gets working async calls" (functions, methods, `@lute` too) | neoc `lute` | 2 |
| 4 | mlua-ir: C2/C3 per E3/E4; C7 per E6 | mlua-ir | 1 |
| 5 | neoc: `@neoc/<name>` rename of the 44 modules (029; done as story 030's M5, 2026-12-07; the rest of this slice is open), errors and argument wording per E3/E4, `Bytes`→`buffer` where binary (crypto, hash, hmac, base64, hex, compress, archive), regenerate definitions; perf criteria naming their reference (E5) | neoc `lute` | 3, 4 |
| 6 | neoc: native third-party loading through require-by-string (E1/E2) in `luau_require.rs`; bump `neoc-module` ABI interface; `neoc-module-spec` `require.feature` rewritten; kit: `lute`/`go` reference kinds, `NEOC_ALLOW`, new definitions drift check, DRY rules | neoc `lute` | 1, 4 |
| 7 | Merge `lute` into `develop`; edge kit publishes; cut v0.3.0 (first release with Lute semantics) | neoc | 5, 6, story 030 progress |
| 8 | Skill: every row of B, run against the published kit (the skill's own rule: only commands that ran) | neoc-module-dev-skill | 7 |
| 9 | Template: E1 loading, `types/<name>.luau`, `require("./workloads")`, `kit.toml` references, v0.3.0 pins, skill bump | neoc-module-template | 7, 8 |
| 10 | Modules, below | each module repo | 9 |

Alignment of existing modules:

- **`@lute/*` crates** (process, system, fs, io, time, task, crypto, net, vm, luau): stay plain mlua (story 030, E8).
  Move the 21 hand-written `invalid argument` messages into one `neoc_vm_core::lute::check_*` helper set; add a check
  that each crate exports what Lute's `definitions/<m>.luau` declares, and nothing unbuilt; add `task`, `net`, `vm`,
  `luau` to `lute-coverage.luau`'s packages; slice 3's shadowing regression covers them.
- **`@neoc/*` (neoc-vm-std, neoc-vm-lib)**: slice 5. Where `@std` overlaps (json, fs, process, crypto, net), add a
  criterion against release Lute and the exact conversion (029).
- **neoc-module-template**: slice 9.
- **neoc-vnd-simd-json** (reference module, on the template): redo from the template; performance criterion against
  `@std/json` on release Lute (E5); return `buffer` nowhere (JSON text stays a string).
- **neoc-vnd-serde-json, neoc-vnd-toml**: pre-template layout (direct `mlua` and workspace `mlua-ir` deps, `native/`,
  no `types/`), so they would fail `kit doctor --strict` today. Regenerate each from the template, port the code,
  then apply slice 9's changes.
- **neoc working tree**: the untracked `crates/neoc-vm-vnd/` (16 former `vnd:` crates) is left over from their move
  out (story 018); delete or move once their repos exist.

---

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
