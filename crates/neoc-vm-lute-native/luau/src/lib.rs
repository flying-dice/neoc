//! `@lute/luau`, as Lute's `lute/luau` builds it (`luteopen_luau`): Luau's parser exposed as Lute's syntax tree
//! (`parse`, `parseExpr`, `span`), its compiler (`compile`, `load`) and its module resolver (`resolveModule`).
//!
//! The module is Lute's own C++ (`cpp/`, from Lute v1.0.0), compiled against the Luau that mlua links and called by the
//! engine as a C function: walking Luau's C++ syntax tree has no safe Rust route, since mlua binds Luau's VM and
//! compiler but not its parser. What changed from Lute's C++ is listed at the top of each file in `cpp/`.
//!
//! - `typeofModule` is absent: it runs Luau's type checker (`Analysis`), which neoc does not build.
//! - `load` runs only what `compile` returned in the same process: the result is a userdata only `compile` makes, as in
//!   Lute, so bytecode read from a file or a string cannot be run (neoc's decision 015, never run Luau bytecode a person
//!   hands over, since Luau does not verify it).
//! - `resolveModule` resolves on the file system as Lute does, with Luau's require navigator and `.luaurc` aliases.
//!   It can test whether a file exists anywhere on disk, not only in the folder `require` is confined to. A
//!   `.config.luau` it runs gets 2 seconds, as in Luau's own `require` (Lute sets no limit): one that runs longer is
//!   stopped, and `resolveModule` raises "configuration execution timed out".
//! - `parse` keeps a `const` declaration's keyword (`localKeyword.text` is `"const"`, for `const x = 1` and `const
//!   function f() end`), so `@std/syntax` prints them back unchanged; Lute's tree says `local` there.
//! - Two crashes of Lute's own file are fixed: `load` refuses an environment that is not a table, and a `[[...]]`
//!   string singleton type parses (as `quoteStyle = "block"`) instead of ending the process. Both, and `const`, are
//!   logged in `.issues/lute/`.
//!
//! The crate's README says how it is specified and tested; `features/` holds the stories.
//!
//! The build (`build.rs`) refuses a `Cargo.lock` whose `luau0-src` is not the one the headers in `luau/` came from.

// The C++ half is entered through the Lua C API: registering its entry point as a C function is unsafe by nature.
// This crate is where that is done, and the one `unsafe` block below is all of it.
#![allow(unsafe_code)]

use std::ffi::c_int;

use neoc_vm_core::mlua::{self, Lua, Table, ffi};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "luau", open }
}

unsafe extern "C-unwind" {
    /// `cpp/luau.cpp`: pushes the module's table, as Lute's `luteopen_luau` does. A `lua_CFunction`.
    fn neoc_luteopen_luau(state: *mut ffi::lua_State) -> c_int;
}

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or its functions.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    // SAFETY: `neoc_luteopen_luau` is a `lua_CFunction` compiled against the headers of the Luau linked here (the
    // build checks the version), so the engine may call it like any C function: it uses only the Lua C API on the
    // state it is given and returns the count of values it pushed (1, the table). Its functions and the errors they
    // raise (C++ exceptions, as mlua's Luau is built) stay inside the engine's protected calls: the engine calls them,
    // never Rust code directly, so no exception crosses a Rust frame. What a script passes them is checked before it
    // reaches a Luau call that trusts its type: `load` takes only a compile result's userdata and a table (or nothing)
    // as its environment, the rest take strings or span tables read through the checked C API; the syntax walk keeps
    // the Lua stack balanced for every node Luau 0.740 builds (its feature-flagged syntax is off) and raises an error,
    // never reads outside the source, when a position is missing. Each is marked `neoc:` in `cpp/` and tested below.
    let opener = unsafe { lua.create_c_function(neoc_luteopen_luau) }?;
    opener.call(())
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
