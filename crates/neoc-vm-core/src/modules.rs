//! The registry of the runtime's modules: every module an mlua-ir `#[module]` declares in a crate the program links, by
//! name. The `@neoc` mount of the resolver (see [`luau_require`](crate::luau_require)) is made from it.
//!
//! neoc's own library is required as `@neoc/<name>` (`require("@neoc/fs")`), beside Lute's `@std/*`, and granted by
//! that name. A crate the runtime does not carry is a native module, granted by its library's bare name. A script
//! reaches a module only through `require`; there is no ambient global.
//!
//! A module appears here by existing: writing `#[mlua_ir::module("@neoc/base64")] pub mod base64 { ... }` registers it
//! (the macro submits it to `mlua_ir::modules()`), wherever the crate that declares it is, as long as the program
//! links that crate. `neoc-vm` links every module of the runtime.

use ::std::borrow::Cow;
use ::std::cmp::max;
use ::std::fmt;
use ::std::sync::Arc;

use mlua::{Lua, Table};
use mlua_ir::ModuleEntry;
use mlua_ir::ir::ModuleKind;

use strsim::levenshtein;

/// The alias neoc's own library answers to: `require("@neoc/fs")`. The resolver mounts it whatever a project's
/// configuration says, as it mounts `@lute`.
pub const ALIAS: &str = "neoc";

/// Soft cap on how many namespace members a `require` error inlines before it truncates with a `(+N more)` tail.
const MAX_AVAILABLE_LIST: usize = 50;

pub(crate) fn entries() -> impl Iterator<Item = &'static ModuleEntry> {
    mlua_ir::modules().into_iter().filter(|entry| entry.kind == ModuleKind::Require)
}

/// The module names (`"@neoc/json"`, ...), sorted.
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

/// Whether `name` is written as a built-in module's grant is: scoped, `@neoc/fs` or `@lute/process`. A native library
/// is granted by its bare name (`simd_json`).
#[must_use]
pub fn is_scoped(name: &str) -> bool {
    name.starts_with('@')
}

/// A name as the policy, the grants and an embedder's scans of a script know it. Luau's require-by-string takes an
/// alias in any case, so `require("@NEOC/json")` loads `@neoc/json`: the `@neoc` scope in any case is `@neoc`. The
/// module's own name keeps its case, and any other name is as given. Every check of a required name goes through this
/// first, so what loads is what is granted.
#[must_use]
pub fn canonical(name: &str) -> Cow<'_, str> {
    let scope = format!("@{ALIAS}/");
    match name.get(..scope.len()) {
        Some(written) if written != scope && written.eq_ignore_ascii_case(&scope) => {
            Cow::Owned(format!("{scope}{}", &name[scope.len()..]))
        }
        _ => Cow::Borrowed(name),
    }
}

/// The name that took the place of a former built-in name: `std:fs` and `lib:json` are `@neoc/fs` and `@neoc/json`
/// now, when the program carries that module. `None` for any other name.
#[must_use]
pub fn renamed(name: &str) -> Option<String> {
    let (namespace, module) = name.split_once(':')?;
    let now = format!("@{ALIAS}/{module}");
    (matches!(namespace, "std" | "lib") && names().any(|known| known == now)).then_some(now)
}

/// Where in a script a `require` was made: the first frame outside the loader that has a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallSite {
    /// The chunk name the script was loaded under (a path, or `<eval>`); `?` when the stack has none.
    pub chunk: String,
    /// The 1-based line of the `require`; `0` when unknown.
    pub line: usize,
    /// The file the chunk's code was read from, by the path its source read it (`a\b.lua`, which Lute names
    /// `./a/b.lua`, as it names `a/b.lua`), when it is known ([`file_of`](crate::luau_require::file_of)): where the line
    /// is. `None` otherwise, when `chunk` is all there is to go by.
    pub file: Option<String>,
}

impl ::std::fmt::Display for CallSite {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        write!(f, "{}:{}", self.chunk, self.line)
    }
}

/// An embedder's say over which modules a script may load. Consulted by `require` for every module that exists, at
/// each call (the policy remembers what it decided: a policy that asks a person asks once). A script on an engine
/// made by [`make_engine`](crate::make_engine) is offered everything; only a [`PackageConfig::policed`](crate::package::PackageConfig::policed) one consults it.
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

/// The policy of an engine, kept in its app data so a module (`@neoc/compile`) can read what the script was granted.
pub(crate) struct PolicyHandle(pub(crate) Arc<dyn RequirePolicy>);

/// The [`RequirePolicy`] `lua`'s `require` consults, or `None` for an engine that offers every module.
#[must_use]
pub fn policy(lua: &Lua) -> Option<Arc<dyn RequirePolicy>> {
    lua.app_data_ref::<PolicyHandle>().map(|handle| handle.0.clone())
}

/// The chunk name of the Luau function mlua's `create_require_function` makes.
const REQUIRE_BY_STRING: &str = "=__mlua_require";

/// The first frame at or above the `require`'s caller that has a line: a Lua frame, not `pcall`, another host
/// function or mlua's require-by-string between the script and the loader.
pub(crate) fn call_site(lua: &Lua) -> CallSite {
    (1..16)
        .find_map(|level| {
            lua.inspect_stack(level, |debug| {
                let line = debug.current_line().filter(|line| *line > 0)?;
                let source = debug.source();
                let chunk = source.source.as_deref().or(source.short_src.as_deref()).unwrap_or("?");
                if chunk == REQUIRE_BY_STRING || chunk == crate::luau_require::REQUIRE_CHUNK {
                    // mlua's require-by-string, and the engine's own `require`, are Luau code between the script and a
                    // native module's loader.
                    return None;
                }
                let chunk = chunk.strip_prefix(['=', '@']).unwrap_or(chunk);
                let file = crate::luau_require::file_of(lua, &debug.function(), chunk);
                Some(CallSite { chunk: chunk.to_owned(), line, file })
            })
            .flatten()
        })
        .unwrap_or(CallSite { chunk: "?".to_owned(), line: 0, file: None })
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

/// `"json"` matches `"@neoc/json"`, and `"kv"` an embedder's namespaced `"neocloud:kv"`: the shortest candidate whose
/// last part, after its scope's `/` or its namespace's `:`, is `name`, ties broken alphabetically.
fn find_by_suffix<'a>(name: &str, candidates: &[&'a str]) -> Option<&'a str> {
    if name.is_empty() {
        return None;
    }
    let (scoped, namespaced) = (format!("/{name}"), format!(":{name}"));
    candidates
        .iter()
        .filter(|c| c.ends_with(&scoped) || c.ends_with(&namespaced))
        .min_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)))
        .copied()
}

fn truncate_list(members: &[&str], cap: usize) -> String {
    match members.split_at(members.len().min(cap)) {
        (shown, []) => shown.join(", "),
        (shown, rest) => format!("{} (+{} more)", shown.join(", "), rest.len()),
    }
}

/// What a "not found" message adds to a name that is not a module: what was meant, and what exists. It is written each
/// part led by a space (` — did you mean "@neoc/json"? available: @neoc/json`), so `""` when there is nothing to add.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hint {
    /// What was meant: `did you mean "@neoc/json"?`, or a former name's new one (`std:fs is now @neoc/fs`).
    pub meant: Option<String>,
    /// What exists where the name was looked for: `@neoc/base64, @neoc/json`, or `@neoc/<name>`.
    pub available: Option<String>,
}

impl fmt::Display for Hint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(meant) = &self.meant {
            write!(f, " — {meant}")?;
        }
        if let Some(list) = &self.available {
            write!(f, " available: {list}")?;
        }
        Ok(())
    }
}

/// The hint for a name that is not a module, among the `known` ones.
#[must_use]
pub fn hint(name: &str, known: &[&str]) -> String {
    closest(name, known).to_string()
}

/// A `require` that found no module, raised as an external error so an embedder (the CLI's diagnostics) tells it from
/// any other failure by its type, `error.downcast_ref::<NotFound>()`, never by its words. A loader that raises is a
/// failure of that loader and is not this.
///
/// It reads as the error it replaced, so a script that catches it gets the same text: `require: unknown module "x"` and
/// the hint from the resolver, and from `package.loaders` what mlua wrote of the runtime error it was (`runtime error:
/// module 'x' not found:` and what each loader said, as it said it).
#[derive(Debug)]
pub struct NotFound {
    /// The name `require` was given.
    pub name: String,
    /// What was meant, and what exists.
    pub hint: Hint,
    /// Where it was looked for, in the order looked, a loader of the script's own included: each line a loader said
    /// (the preload loader's own line aside, which is the hint), then the policy's advice. Empty from the resolver.
    pub tried: Vec<String>,
    /// Everything said, as it was said, for the text.
    said: Said,
}

#[derive(Debug)]
enum Said {
    /// By the resolver, of a name below a mount that is no module there (`@neoc/jsn`).
    Resolver,
    /// By `package.loaders`: each loader's text, one after another.
    Loaders(String),
}

impl NotFound {
    /// The resolver's: `name` is below a mount, and no module there; what was meant is among `known`.
    #[must_use]
    pub fn unknown(name: &str, known: &[&str]) -> Self {
        Self { name: name.to_owned(), hint: closest(name, known), tried: Vec::new(), said: Said::Resolver }
    }

    /// `package.loaders`': every loader said why not, and `said` is all they said, one after another. `hint` is the
    /// preload loader's, and `tried` the lines of the others.
    #[must_use]
    pub fn searched(name: &str, hint: Hint, tried: Vec<String>, said: String) -> Self {
        Self { name: name.to_owned(), hint, tried, said: Said::Loaders(said) }
    }
}

impl fmt::Display for NotFound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.said {
            Said::Resolver => write!(f, "require: unknown module {:?}{}", self.name, self.hint),
            Said::Loaders(said) => write!(f, "runtime error: module '{}' not found:{said}", self.name),
        }
    }
}

impl std::error::Error for NotFound {}

/// What was meant by a name that is not a module, among the `known` ones, and what exists.
#[must_use]
pub fn closest(name: &str, known: &[&str]) -> Hint {
    // the scope of a scoped name with its slash (`@neoc/` for `@neoc/jsn`), or the namespace of a namespaced one with
    // its colon (`neocloud:` for `neocloud:htp`)
    let namespace = name
        .strip_prefix('@')
        .and_then(|rest| rest.find('/'))
        .map(|pos| &name[..=pos + 1])
        .or_else(|| name.find(':').map(|pos| &name[..=pos]));
    let suggestion = if namespace.is_some() {
        find_closest(name, known, max(1, name.len() / 3))
    } else {
        find_by_suffix(name, known)
    };
    let available = match namespace {
        Some(namespace) => {
            let mut members: Vec<&str> = known.iter().filter(|k| k.starts_with(namespace)).copied().collect();
            members.sort_unstable();
            (!members.is_empty()).then(|| truncate_list(&members, MAX_AVAILABLE_LIST))
        }
        None if suggestion.is_none() => Some(format!("@{ALIAS}/<name>")),
        None => None,
    };
    Hint { meant: suggestion.map(|suggestion| format!("did you mean {suggestion:?}?")), available }
}

/// The error an embedder with its own `require` raises for a name that is not a module: what was meant, and what exists
/// ([`NotFound::unknown`]).
#[must_use]
pub fn unknown_module(name: &str, known: &[&str]) -> mlua::Error {
    mlua::Error::external(NotFound::unknown(name, known))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::{PackageConfig, install as install_package};

    fn site_seen_from(chunk: &str, source: &str) -> CallSite {
        let lua = Lua::new();
        let here = lua.create_function(|lua, ()| Ok(call_site(lua).to_string())).unwrap();
        lua.globals().set("here", here).unwrap();
        let seen: String = lua.load(source).set_name(chunk).eval().unwrap();
        let (chunk, line) = seen.rsplit_once(':').unwrap();
        CallSite { chunk: chunk.to_owned(), line: line.parse().unwrap(), file: None }
    }

    #[test]
    fn the_call_site_is_the_line_of_the_script_that_called() {
        let site = site_seen_from("scripts/a.lua", "local x = 1\n\nreturn here()");
        assert_eq!(site, CallSite { chunk: "scripts/a.lua".into(), line: 3, file: None });
        assert_eq!(site.to_string(), "scripts/a.lua:3");
    }

    #[test]
    fn a_host_function_between_the_script_and_the_loader_is_looked_through() {
        let site = site_seen_from("<eval>", "local x = 1\nlocal _, seen = pcall(here)\nreturn seen");
        assert_eq!(site, CallSite { chunk: "<eval>".into(), line: 2, file: None });
    }

    struct Deny;

    impl RequirePolicy for Deny {
        fn permit(&self, module: &str, site: &CallSite) -> Result<(), String> {
            Err(format!("{module} at {site} refused"))
        }
    }

    #[test]
    fn a_policy_is_kept_with_the_engine_and_a_refusal_names_the_site() {
        let error =
            permission_denied("@neoc/x", &CallSite { chunk: "a.lua".into(), line: 4, file: None }, "no");
        assert_eq!(error.to_string(), "require: permission denied for module \"@neoc/x\" at a.lua:4 — no");
        let lua = Lua::new();
        assert!(policy(&lua).is_none());
        install_package(&lua, &PackageConfig::default().policed(Arc::new(Deny))).unwrap();
        assert!(policy(&lua).is_some_and(|policy| policy.granted().is_none()));
    }

    #[test]
    fn the_closest_name_wins_and_ties_break_alphabetically() {
        assert_eq!(find_closest("@neoc/jsn", &["@neoc/json", "@neoc/base64"], 2), Some("@neoc/json"));
        assert_eq!(find_closest("@neoc/json", &["@neoc/json"], 2), None);
        assert_eq!(find_closest("@neoc/zzz", &["@neoc/bbb", "@neoc/aaa"], 3), Some("@neoc/aaa"));
    }

    #[test]
    fn a_hint_names_what_was_meant_and_what_the_scope_holds() {
        let known = ["@neoc/json", "@neoc/base64", "@lute/process"];
        assert_eq!(
            hint("@neoc/jsn", &known),
            r#" — did you mean "@neoc/json"? available: @neoc/base64, @neoc/json"#
        );
        assert_eq!(
            hint("@lute/proces", &known),
            r#" — did you mean "@lute/process"? available: @lute/process"#
        );
        // a scope with nothing in it lists nothing; a bare name is matched on its last part
        assert_eq!(hint("@acme/x", &known), "");
        // a namespaced name (an embedder's `neocloud:http`) is matched within its namespace
        assert_eq!(
            hint("neocloud:htp", &["neocloud:http", "@neoc/http"]),
            r#" — did you mean "neocloud:http"? available: neocloud:http"#
        );
        assert_eq!(hint("json", &known), r#" — did you mean "@neoc/json"?"#);
        // a bare name is matched on the last part of an embedder's namespaced module too (`require("kv")` in NeoCloud)
        assert_eq!(hint("kv", &["neocloud:kv", "@neoc/json"]), r#" — did you mean "neocloud:kv"?"#);
        assert_eq!(hint("http", &["neocloud:http", "@neoc/http"]), r#" — did you mean "@neoc/http"?"#);
        assert_eq!(hint("nothing", &known), " available: @neoc/<name>");
        assert_eq!(hint("", &known), " available: @neoc/<name>");
    }

    #[test]
    fn a_scoped_name_is_a_built_in_grant_and_a_bare_one_a_native_library() {
        assert!(is_scoped("@neoc/fs") && is_scoped("@lute/process"));
        assert!(!is_scoped("simd_json") && !is_scoped("std:fs"));
    }

    #[test]
    fn the_resolvers_not_found_is_typed_and_reads_as_it_did() {
        let error = unknown_module("@neoc/jsn", &["@neoc/json"]);
        let Some(not_found) = error.downcast_ref::<NotFound>() else {
            panic!("not a NotFound: {error:?}");
        };
        assert_eq!(not_found.name, "@neoc/jsn");
        assert_eq!(
            not_found.hint,
            Hint {
                meant: Some(r#"did you mean "@neoc/json"?"#.to_owned()),
                available: Some("@neoc/json".to_owned())
            }
        );
        assert!(not_found.tried.is_empty());
        // its parts are seen in a debug print, as a test failure shows them
        let shown = format!("{not_found:?}");
        assert!(shown.contains(r#"name: "@neoc/jsn""#) && shown.contains("Resolver"), "{shown}");
        let searched = NotFound::searched(
            "x",
            not_found.hint.clone(),
            vec!["no file './x.luau'".to_owned()],
            String::new(),
        );
        assert!(format!("{searched:?}").contains("Loaders"), "{searched:?}");
        assert_eq!(
            error.to_string(),
            r#"require: unknown module "@neoc/jsn" — did you mean "@neoc/json"? available: @neoc/json"#
        );
        assert_eq!(Hint::default().to_string(), "");
    }

    #[test]
    fn the_neoc_scope_in_any_case_is_neoc_and_the_module_keeps_its_case() {
        assert_eq!(canonical("@NEOC/json"), "@neoc/json");
        assert_eq!(canonical("@Neoc/Json"), "@neoc/Json");
        assert!(matches!(canonical("@neoc/json"), Cow::Borrowed("@neoc/json")));
        for other in ["@lute/fs", "@LUTE/fs", "@neocx/json", "@NEOC", "neocloud:kv", "json", "", "@né/x"] {
            assert!(matches!(canonical(other), Cow::Borrowed(same) if same == other), "{other}");
        }
    }

    #[test]
    fn a_former_name_is_renamed_only_to_a_module_the_program_carries() {
        // the tests link one module of neoc's own, `@neoc/neoctest` (in `luau_require`'s tests)
        assert_eq!(renamed("lib:neoctest").as_deref(), Some("@neoc/neoctest"));
        assert_eq!(renamed("std:neoctest").as_deref(), Some("@neoc/neoctest"));
        assert_eq!(renamed("vnd:neoctest"), None);
        assert_eq!(renamed("std:nothing"), None);
        assert_eq!(renamed("neoctest"), None);
    }
}
