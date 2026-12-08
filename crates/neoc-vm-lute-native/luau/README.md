# neoc-vm-lute-luau: `@lute/luau`

Lute's `@lute/luau` module for neoc: Luau's parser as a syntax tree that keeps every token, comment and space (`parse`,
`parseExpr`, `span`), its compiler (`compile`, `load`) and its module resolver (`resolveModule`). A script loads it with
`require("@lute/luau")` once it is granted (`neoc run --allow @lute/luau`, `NEOC_ALLOW`, `neoc.json` or `-A`). The
grant trusts the script with everything the module can do: `load` runs code, and `resolveModule` tests whether a file
exists anywhere on disk ([decision 031](../../neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)).

## The reference

Lute v1.0.0, pinned as the submodule `crates/neoc-vm-lute/lute`:

- `definitions/luau.luau`: the API and the syntax tree's types (`parse`, `parseExpr`, `span.create`, `compile`, `load`,
  `resolveModule`, and `typeofModule`).
- `lute/luau/src/luau.cpp` (with `lute/luau/include/lute/luau.h`): the behaviour, which wins where it differs from the
  definitions (error messages, the option names `compile` reads, what `span.create` accepts).

The module is Lute's own C++, in `cpp/`, compiled against the Luau that `mlua` links (the build refuses a `Cargo.lock`
whose `luau0-src` is not the one the headers in `luau/` came from). Walking Luau's C++ syntax tree has no safe Rust
route, so the Rust half is one function that hands the engine the C entry point; each change to Lute's C++ is marked
`neoc:` where it is made. The coverage gates count the Rust lines of `src/`; the C++ is held by the features.

Where neoc differs from Lute, the source says so beside the code and story 030 records it
(`crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md`):

- `typeofModule` is absent: it runs Luau's type checker, which neoc does not build
  ([decision 032](../../neoc/requirements/decisions/032-no-luau-type-checker-for-now.md)).
- `load` takes only what `compile` returned in the same process, as Lute's does, and refuses an environment that is not
  a table, where Lute reads it as a table and crashes (`.issues/lute/load-reads-a-non-table-environment-as-a-table.md`).
- `parse` keeps `const` as written (`.issues/lute/the-syntax-tree-keeps-local-for-a-const-declaration.md`) and reads a
  `[[...]]` string type, which crashes Lute (`.issues/lute/a-block-string-type-corrupts-the-tree-and-crashes.md`).
- `resolveModule` gives a `.config.luau` it runs two seconds, as Luau's own `require` does; Lute sets no limit.

## Layout

| Path | What |
| --- | --- |
| `src/lib.rs` | the module's registration: the C entry point, and the table it pushes |
| `src/lib_tests.rs` | unit tests |
| `cpp/` | Lute's C++ for the module (`luau.cpp`, its module resolver, its file system), changes marked `neoc:` |
| `luau/` | the Luau headers the C++ is compiled against |
| `build.rs` | compiles `cpp/`, and checks the headers against the Luau mlua links |
| `features/*.feature` | the module's capabilities as user stories, run against the built `neoc` |

## Tests

The features are the black-box specification: each is a story in the user's words, and each scenario runs a Luau
script through the built `neoc` binary, granted as a user grants it, and checks what it printed and its exit status.
They run in `neoc`'s cucumber suite (`crates/neoc/tests/features.rs`), which finds the `features/` folder of every
runtime crate. Each expected output is what the pinned Lute v1.0.0 prints for the same script (`scripts/lute.sh run`,
on macOS); `@linux @needs-docker` scenarios run neoc and Lute side by side in Lute's image. A scenario tagged
`@lute-bug` states a bug of Lute's that neoc does not copy, and `@neoc-only` something Lute does not have (the grant,
a limit); neither is compared with Lute. The unit tests cover the variants the stories leave out: each tag of the
tree, each option, each error's wording.

```sh
# the unit tests
cargo test -p neoc-vm-lute-luau --lib

# this crate's features alone, against the neoc cargo builds (an absolute --input replaces the folders the runner finds)
cargo test -p neoc --test features -- --input "$PWD/crates/neoc-vm-lute-native/luau/features/*.feature"

# both coverage gates for this crate (white box: the unit tests; black box: the instrumented neoc driven by these
# features alone), each 100% of the lines of src/
scripts/lute.sh run scripts/lute-coverage.luau target/coverage-luau both neoc-vm-lute-luau
```
