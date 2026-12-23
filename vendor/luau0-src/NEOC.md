# luau0-src, changed for neoc

A copy of [luau0-src](https://crates.io/crates/luau0-src) 0.22.0+luau740, which mlua-sys builds Luau from; the root
`Cargo.toml` puts it in place of the published one. The first commit of this folder is the copy as published. What was
changed since is marked `NEOC` where it is:

- **Luau's own assertions are off in a release build** (`src/lib.rs`): `NDEBUG` was not set, which cost about 15%. A
  debug build keeps them. A change to a C++ file here builds Luau again.
- **Native code for what is called often** (`CodeGen/src/CodeGenContext.cpp`, from `Tiers`). Luau compiles a whole chunk
  as it loads or not at all, which makes loading three times as long. Here a function is compiled at its 200th call, or
  at its first if it has a loop and is not large; `--!native` and `@native` at the first. `luau_load` has each function
  start at a `NATIVECALL` that has no native code yet, so that the interpreter pays nothing for the counting afterwards.
  A loop that is already running stays interpreted. What compiling needs (4 MB of addresses, the code that enters native
  code) is made for the first function, so that a short script does not pay for it. `NEOC_NATIVE=off` interprets everything; `eager` compiles
  each function at its first call.
- **One copy of the native code for all VMs of the process.** A function goes by its chunk's identity, a hash of the
  bytecode with a key of the process's own (`VM/src/lvmload.cpp`), and its place in the chunk.
- **Freed pages of native code are used again** (`CodeGen/src/CodeAllocator.cpp`), else a process that makes and closes
  VMs would run out of the 256 MB there may be. A function's constants are in the same pages as its code.
- **A concatenation writes numbers straight into its result** (`VM/src/lvmutils.cpp`, `luaV_concat`): each was a string
  of its own first. `"k" .. i` takes half the time.
- **Work in progress, not proven: only a table's keys and constants are interned** (`VM/src/lstring.cpp`, from
  `luaS_newlstrlazy`). Luau put every string it made in one table of the VM. Here two strings may have the same content at
  two addresses, so they are compared with `luaS_equal`, never by pointer; `luaS_intern` gives the one that is a key. A
  small weak cache of recent strings of up to 128 bytes (2 KB, up to 128 KB, more only where most strings are found in it)
  lets values that repeat share one object. The collector takes the dead out of it before it frees the first string.
  Native code compares `x == "text"` by address, then length, then `CMP_ANY`, whose second operand may be a constant now
  (`IrTranslation.cpp`, both lowerings). A removed key keeps its hash for `next` (`removeentry` in `lgc.cpp`), and an
  empty entry of a table with weak keys and values is marked dead too: its key would point to freed memory.
- `table.concat` writes numbers straight into its result (`VM/src/ltablib.cpp`).
- `luau_codegen_isnative` tells whether a function has native code, for tests.
- `Proto` keeps its layout, which `crates/neoc-moved` has a copy of: the identity is in `userdata`, and the count in
  `cost`, which only Luau's inliner reads. That inliner (`luau_enable_jit_inliner`) must not be turned on.

Taking a newer Luau: copy the published crate over this folder in a commit of its own, then apply the marked changes again.
Not 0.748 (mlua 0.12.3) for now: it has no 64-bit integers any more, which scripts have, and was no faster with native code.
