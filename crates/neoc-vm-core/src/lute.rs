//! The registry of Lute's native modules: `@lute/process`, `@lute/system` and the others Lute builds in C++, written
//! here in Rust, one crate each (`neoc-vm-lute-<module>`, in `crates/neoc-vm-lute-native/<module>`).
//!
//! A module appears here by existing, as the built-in modules do in [`modules`](crate::modules): its crate submits a
//! [`LuteModule`] (`neoc_vm_core::inventory::submit!`), and a program that links the crate offers it. Luau's
//! require-by-string reaches it at `@lute/<name>` ([`luau_require`](crate::luau_require)), and the engine's
//! [`RequirePolicy`](crate::modules::RequirePolicy) is asked about it under that name, `@lute/process`, as about any
//! built-in module: Lute's pure-Luau `@std` and `@batteries` need no grant, since they can only use what was granted.

use mlua::{Lua, Table};

/// One of Lute's native modules: its name below `@lute` (`process`, `net/client`) and what builds its table.
pub struct LuteModule {
    /// The module's path below `@lute`, `/`-separated, without an extension: `process` is `@lute/process`.
    pub name: &'static str,
    /// Builds the module's table in `lua`, as Lute's `luteopen_<module>` pushes it.
    pub open: fn(&Lua) -> mlua::Result<Table>,
}

inventory::collect!(LuteModule);

/// The alias Lute's native modules answer to: `require("@lute/process")`.
pub const ALIAS: &str = "lute";

/// The native module `name` (below `@lute`), when the program links it.
#[must_use]
pub fn module(name: &str) -> Option<&'static LuteModule> {
    inventory::iter::<LuteModule>.into_iter().find(|module| module.name == name)
}

/// The names of the native modules the program links, sorted.
#[must_use]
pub fn names() -> Vec<&'static str> {
    let mut names: Vec<&str> = inventory::iter::<LuteModule>.into_iter().map(|module| module.name).collect();
    names.sort_unstable();
    names
}

/// The name a policy is asked about for the native module `name`: `@lute/process`.
#[must_use]
pub fn grant_name(name: &str) -> String {
    format!("@{ALIAS}/{name}")
}

/// Whether `path` (below `@lute`, empty for the root) is a folder of native modules: a prefix of one's name.
#[must_use]
pub fn is_dir(path: &str) -> bool {
    is_dir_of(path, |_| true)
}

/// Whether `path` (below `@lute`, empty for the root) is a folder of the native modules `include` keeps: a prefix of
/// one's name. The root is always a folder.
#[must_use]
pub fn is_dir_of(path: &str, include: impl Fn(&str) -> bool) -> bool {
    path.is_empty() || {
        let prefix = format!("{path}/");
        inventory::iter::<LuteModule>
            .into_iter()
            .any(|module| module.name.starts_with(&prefix) && include(module.name))
    }
}

/// The native module a virtual file below `@lute` stands for, as Lute's file system of modules has them
/// (`lute/require/src/lutevfs.cpp`): `process.luau` is `process`, and `net/init.luau` is `net` when `net` is also a
/// folder (`net/client`). Only `.luau` files exist there.
#[must_use]
pub fn file(path: &str) -> Option<&'static LuteModule> {
    let module = path.strip_suffix(".luau")?;
    let (name, is_init) = module.strip_suffix("/init").map_or((module, false), |folder| (folder, true));
    let found = self::module(name)?;
    (is_init == is_dir(name)).then_some(found)
}
