//! The registry of the runtime's modules: every module an mlua-ir `#[module]` declares in a crate the program links, by
//! name. `package.preload` (see [`package`](crate::package)) is made from it.
//!
//! Two namespaces: `std:*` mirrors the Rust standard library, `lib:*` is gap-fillers and neoc's
//! own modules. A crate the runtime does not carry is a native module on `package.cpath`. A script reaches a module only through
//! `require("namespace:name")`; there is no ambient global.
//!
//! A module appears here by existing: writing `#[mlua_ir::module("lib:base64")] pub mod base64 { ... }` registers it
//! (the macro submits it to `mlua_ir::modules()`), wherever the crate that declares it is, as long as the program
//! links that crate. `neoc-vm` links every module of the runtime.

use ::std::cmp::max;
use ::std::sync::Arc;

use mlua::{Lua, Table};
use mlua_ir::ModuleEntry;
use mlua_ir::ir::ModuleKind;

use crate::package::{PackageConfig, install as install_package};
use strsim::levenshtein;

/// Soft cap on how many namespace members a `require` error inlines before it truncates with a `(+N more)` tail.
const MAX_AVAILABLE_LIST: usize = 50;

pub(crate) fn entries() -> impl Iterator<Item = &'static ModuleEntry> {
    mlua_ir::modules().into_iter().filter(|entry| entry.kind == ModuleKind::Require)
}

/// The module names (`"lib:json"`, ...), sorted.
pub fn names() -> impl Iterator<Item = &'static str> {
    entries().map(|entry| entry.name)
}

/// Builds the module `name` in `lua`, or `None` when there is no such module. Each call builds a new table: the
/// caller caches it so that every `require` of one module sees the same table. This is the seam for an embedder that
/// wants its own `require` over the subset of [`names`] it offers.
#[must_use]
pub fn build(lua: &Lua, name: &str) -> Option<mlua::Result<Table>> {
    entries().find(|entry| entry.name == name).map(|entry| (entry.install)(lua))
}

/// Installs `package` and `require` over every module (and no files: see [`PackageConfig`] for those).
///
/// # Errors
/// Fails when a module cannot be built.
pub fn install(lua: &Lua) -> mlua::Result<()> {
    install_package(lua, &PackageConfig::default())
}

/// Installs `package` and `require` over only the modules named in `allowed`; any other name is not found. A
/// `std:thread` worker the script starts is built with the same subset (this installs the engine's
/// [worker engine](crate::engine::set_worker_engine); call that afterwards to replace it).
///
/// # Errors
/// Fails when a module cannot be built.
pub fn install_allowed(lua: &Lua, allowed: &[&str]) -> mlua::Result<()> {
    install_package(lua, &PackageConfig::default().allowing(allowed))
}

/// Where in a script a `require` was made: the first frame outside the loader that has a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallSite {
    /// The chunk name the script was loaded under (a path, or `<eval>`); `?` when the stack has none.
    pub chunk: String,
    /// The 1-based line of the `require`; `0` when unknown.
    pub line: usize,
}

impl ::std::fmt::Display for CallSite {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        write!(f, "{}:{}", self.chunk, self.line)
    }
}

/// An embedder's say over which modules a script may load. Consulted by `require` for every module that exists, at
/// each call (the policy remembers what it decided: a policy that asks a person asks once). A script on an engine
/// made by [`make_engine`](crate::make_engine) is offered everything; only [`install_policed`] consults one.
pub trait RequirePolicy: Send + Sync {
    /// Whether `module` may load at `site`. `Err` is the reason it may not, shown after the error's message: it
    /// should say how to allow the module.
    ///
    /// # Errors
    /// The reason the module is refused.
    fn permit(&self, module: &str, site: &CallSite) -> Result<(), String>;

    /// Whether the native library `module` (a bare name), found at `file`, may load at `site`. A native library runs
    /// with the process's full power, so a policy may ask about it differently from a built-in. By default it is
    /// decided as any module is.
    ///
    /// # Errors
    /// The reason the library is refused.
    fn permit_native(&self, module: &str, file: &str, site: &CallSite) -> Result<(), String> {
        let _ = file;
        self.permit(module, site)
    }

    /// The modules the policy has granted for good, or `None` when it grants everything. What a compiled executable
    /// of this script is given to carry: a grant for this run only (an "allow once" answer) is not among them.
    fn granted(&self) -> Option<Vec<String>> {
        None
    }

    /// What to add at the end of the error `require` raises when no loader found `module`: a line of advice for a
    /// module this policy knows the person expects to be there. Nothing by default.
    fn not_found(&self, module: &str) -> Option<String> {
        let _ = module;
        None
    }
}

/// The policy of an engine, kept in its app data so a module (`lib:compile`) can read what the script was granted.
pub(crate) struct PolicyHandle(pub(crate) Arc<dyn RequirePolicy>);

/// The [`RequirePolicy`] `lua`'s `require` consults, or `None` for an engine that offers every module.
#[must_use]
pub fn policy(lua: &Lua) -> Option<Arc<dyn RequirePolicy>> {
    lua.app_data_ref::<PolicyHandle>().map(|handle| handle.0.clone())
}

/// [`install`] with `policy` consulted when a module loads. A `std:thread` worker the script starts is built the same
/// way, under the same policy.
///
/// # Errors
/// Fails when a module cannot be built.
pub fn install_policed(lua: &Lua, policy: Arc<dyn RequirePolicy>) -> mlua::Result<()> {
    install_package(lua, &PackageConfig::default().policed(policy))
}

/// The first frame at or above the `require`'s caller that has a line: a Lua frame, not `pcall` or another host
/// function between the script and the loader.
pub(crate) fn call_site(lua: &Lua) -> CallSite {
    (1..16)
        .find_map(|level| {
            lua.inspect_stack(level, |debug| {
                let line = debug.current_line().filter(|line| *line > 0)?;
                let source = debug.source();
                let chunk = source.source.as_deref().or(source.short_src.as_deref()).unwrap_or("?");
                let chunk = chunk.strip_prefix(['=', '@']).unwrap_or(chunk);
                Some(CallSite { chunk: chunk.to_owned(), line })
            })
            .flatten()
        })
        .unwrap_or(CallSite { chunk: "?".to_owned(), line: 0 })
}

pub(crate) fn permission_denied(module: &str, site: &CallSite, reason: &str) -> mlua::Error {
    mlua::Error::external(format!("require: permission denied for module {module:?} at {site} — {reason}"))
}

fn find_closest<'a>(requested: &str, candidates: &[&'a str], threshold: usize) -> Option<&'a str> {
    candidates
        .iter()
        .filter(|c| **c != requested)
        .map(|c| (*c, levenshtein(requested, c)))
        .filter(|(_, d)| *d <= threshold)
        .min_by(|(a, da), (b, db)| da.cmp(db).then_with(|| a.cmp(b)))
        .map(|(c, _)| c)
}

/// `"json"` matches `"lib:json"`: the shortest candidate with that suffix, ties broken alphabetically.
fn find_by_suffix<'a>(name: &str, candidates: &[&'a str]) -> Option<&'a str> {
    if name.is_empty() {
        return None;
    }
    let suffix = format!(":{name}");
    candidates
        .iter()
        .filter(|c| c.ends_with(&suffix))
        .min_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)))
        .copied()
}

fn truncate_list(members: &[&str], cap: usize) -> String {
    match members.split_at(members.len().min(cap)) {
        (shown, []) => shown.join(", "),
        (shown, rest) => format!("{} (+{} more)", shown.join(", "), rest.len()),
    }
}

/// What a "not found" message adds to a name that is not a module: what was meant, and what exists, each led by a
/// space (so `""` when there is nothing to add).
#[must_use]
pub fn hint(name: &str, known: &[&str]) -> String {
    let namespace = name.find(':').map(|pos| &name[..pos]);
    let suggestion = if namespace.is_some() {
        find_closest(name, known, max(1, name.len() / 3))
    } else {
        find_by_suffix(name, known)
    };
    let mut message = String::new();
    if let Some(suggestion) = suggestion {
        message.push_str(&format!(" — did you mean {suggestion:?}?"));
    }
    let available = match namespace {
        Some(namespace) => {
            let prefix = format!("{namespace}:");
            let mut members: Vec<&str> = known.iter().filter(|k| k.starts_with(&prefix)).copied().collect();
            members.sort_unstable();
            (!members.is_empty()).then(|| truncate_list(&members, MAX_AVAILABLE_LIST))
        }
        None if suggestion.is_none() => Some("std:<name>, lib:<name>".to_owned()),
        None => None,
    };
    if let Some(list) = available {
        message.push_str(&format!(" available: {list}"));
    }
    message
}

/// The error an embedder with its own `require` raises for a name that is not a module: what was meant, and what exists.
#[must_use]
pub fn unknown_module(name: &str, known: &[&str]) -> mlua::Error {
    mlua::Error::external(format!("require: unknown module {name:?}{}", hint(name, known)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site_seen_from(chunk: &str, source: &str) -> CallSite {
        let lua = Lua::new();
        let here = lua.create_function(|lua, ()| Ok(call_site(lua).to_string())).unwrap();
        lua.globals().set("here", here).unwrap();
        let seen: String = lua.load(source).set_name(chunk).eval().unwrap();
        let (chunk, line) = seen.rsplit_once(':').unwrap();
        CallSite { chunk: chunk.to_owned(), line: line.parse().unwrap() }
    }

    #[test]
    fn the_call_site_is_the_line_of_the_script_that_called() {
        let site = site_seen_from("scripts/a.lua", "local x = 1\n\nreturn here()");
        assert_eq!(site, CallSite { chunk: "scripts/a.lua".into(), line: 3 });
        assert_eq!(site.to_string(), "scripts/a.lua:3");
    }

    #[test]
    fn a_host_function_between_the_script_and_the_loader_is_looked_through() {
        let site = site_seen_from("<eval>", "local x = 1\nlocal _, seen = pcall(here)\nreturn seen");
        assert_eq!(site, CallSite { chunk: "<eval>".into(), line: 2 });
    }

    struct Deny;

    impl RequirePolicy for Deny {
        fn permit(&self, module: &str, site: &CallSite) -> Result<(), String> {
            Err(format!("{module} at {site} refused"))
        }
    }

    #[test]
    fn a_policy_is_kept_with_the_engine_and_a_refusal_names_the_site() {
        let error = permission_denied("lib:x", &CallSite { chunk: "a.lua".into(), line: 4 }, "no");
        assert_eq!(error.to_string(), "require: permission denied for module \"lib:x\" at a.lua:4 — no");
        let lua = Lua::new();
        assert!(policy(&lua).is_none());
        install_policed(&lua, Arc::new(Deny)).unwrap();
        assert!(policy(&lua).is_some_and(|policy| policy.granted().is_none()));
    }

    #[test]
    fn the_closest_name_wins_and_ties_break_alphabetically() {
        assert_eq!(find_closest("lib:jsn", &["lib:json", "lib:base64"], 2), Some("lib:json"));
        assert_eq!(find_closest("lib:json", &["lib:json"], 2), None);
        assert_eq!(find_closest("lib:zzz", &["lib:bbb", "lib:aaa"], 3), Some("lib:aaa"));
    }
}
