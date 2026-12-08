//! The executable spec every native neoc module shares: the cucumber-rs [`World`](Spec), the kit's contract, the
//! script runner and its one-line result protocol, the steps every module needs and the standard features (require,
//! types, performance), all at the `NeoC` version the module builds against.
//!
//! A module's `tests/spec.rs` keeps only its own steps and fixtures, and one call:
//!
//! ```ignore
//! use cucumber::{then, when};
//! use neoc_module_spec::Spec;
//!
//! #[when(regex = r"^I encode (.+)$")]
//! fn encode(world: &mut Spec, value: String) {
//!     world.call = Some(format!("simd_json.encode({})", neoc_module_spec::input(&value)));
//! }
//!
//! #[then(regex = r"^I get the JSON (.+)$")]
//! fn exact_json(world: &mut Spec, json: String) {
//!     assert_eq!(world.value_text(), json);
//! }
//!
//! fn main() {
//!     neoc_module_spec::run(env!("CARGO_MANIFEST_DIR"));
//! }
//! ```
//!
//! The module's name, its bench gate and its references come from its `bench/kit.toml` (`SPEC_CONFIG` names another),
//! never typed again. [`run`] runs the module's own `features/` and the standard features this crate ships, rendered
//! for the module, in one cucumber run; a module file with a standard feature's name is refused, so no copy drifts.
//!
//! The kit runs it (`neoc-kit spec`) with:
//!
//! - `NEOC`: the neoc binary to run scenarios with.
//! - `SPEC_LIBRARY`: the built library, `neoc-<name>.so` (`.dylib` on macOS). A copy named as cargo names it,
//!   `lib<name>.<ext>`, is what the alias `@<name>` of the scenario scripts' `.luaurc` leads to.
//! - `SPEC_BENCH_REPORT`: the kit's bench.json; `@kit` scenarios (performance) run only when it is given.
//! - `SPEC_CONFIG` and `SPEC_MODULE`: the kit.toml it read and the module's name, checked against what the spec reads.
//!
//! Each scenario is one Luau script that requires the module as a user's script would, `require("@<name>")`, and prints
//! one result line; the Rust steps judge it.

// This crate is a test harness: a step that does not hold, or a fixture that cannot be read, panics, which is how
// cucumber fails a scenario (and the kit fails its run). cucumber passes captured arguments by value.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::missing_panics_doc)]

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use cucumber::World;

mod config;
mod features;
#[allow(clippy::needless_pass_by_value)]
mod steps;

pub use config::{Config, Reference};

// Depended on for its `testing` feature, which the module's unit tests use (`neoc_module::testing`).
use neoc_module as _;

/// The world of every scenario: what the generic steps record, the expression a When step calls, and any state of
/// the module's own steps ([`Spec::state`]).
#[derive(Default, World)]
pub struct Spec {
    /// The Luau expression a When step calls; a Then step judges its [`outcome`](Spec::outcome).
    pub call: Option<String>,
    installed: bool,
    allowed: bool,
    /// What the folder an alias names holds, for the scenarios that require the module through an alias.
    placement: Placement,
    output: Option<Output>,
    /// Declared members: name to whether it is declared as a function.
    declared: Vec<(String, bool)>,
    /// Exported members: name to its Luau type.
    exported: Vec<(String, String)>,
    /// The operation and reference a performance step names.
    benched: Option<(String, String)>,
    state: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
}

impl fmt::Debug for Spec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Spec")
            .field("call", &self.call)
            .field("installed", &self.installed)
            .finish_non_exhaustive()
    }
}

/// What the folder an alias names holds.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Placement {
    /// The library under test, as `<module>.<ext>`.
    #[default]
    Installed,
    /// Nothing.
    Missing,
    /// A copy of the library whose ABI string names another neoc.
    OtherNeoc,
}

/// How the script names the module under test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// `require("@libs/<module>")`, `libs` being an alias to the folder (`.luaurc`).
    Alias,
    /// `require("./libs/<module>")`.
    Relative,
}

/// A copy of `library`'s bytes whose ABI string says another mlua version, the same length, so that nothing else
/// moves: what a module built for another neoc carries. Every occurrence of the exact NUL-terminated string
/// [`neoc_module::ABI`] (what `neoc_module_abi` returns) is replaced, not any text that merely looks like one.
fn for_another_neoc(library: &[u8]) -> Vec<u8> {
    let marker = format!("{}\0", neoc_module::ABI).into_bytes();
    let mut stale = marker.clone();
    let version_end = stale.len() - 2;
    stale[version_end] = if stale[version_end] == b'9' { b'8' } else { b'9' };
    let mut bytes = library.to_vec();
    let mut replaced = 0;
    let mut at = 0;
    while let Some(found) = bytes[at..].windows(marker.len()).position(|window| window == marker) {
        let start = at + found;
        bytes[start..start + marker.len()].copy_from_slice(&stale);
        at = start + marker.len();
        replaced += 1;
    }
    assert!(
        replaced > 0,
        "the library does not carry the ABI string {:?} of this neoc-module",
        neoc_module::ABI
    );
    bytes
}

/// Runs a script that requires the module under test the way `reach` says, in a project of its own (a `.luaurc` with
/// the alias `libs`, the folder `libs` as `placement` says), with the module granted or not.
fn run_in_project(reach: Reach, placement: Placement, allowed: bool) -> Output {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let project = scratch("projects").join(format!("project{}", COUNT.fetch_add(1, Ordering::Relaxed)));
    let libs = project.join("libs");
    std::fs::create_dir_all(&libs).unwrap_or_else(|e| panic!("{}: {e}", libs.display()));
    let module = &config().module;
    if placement != Placement::Missing {
        let library = library();
        let ext = library.extension().unwrap_or_default().to_string_lossy();
        // a cargo-style stem: the loader strips the one `lib` the harness adds, so a module named `libgit2` is `libgit2`
        let file = libs.join(format!("lib{module}.{ext}"));
        let bytes = std::fs::read(library).unwrap_or_else(|e| panic!("{}: {e}", library.display()));
        let bytes = if placement == Placement::OtherNeoc { for_another_neoc(&bytes) } else { bytes };
        std::fs::write(&file, bytes).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    }
    std::fs::write(project.join(".luaurc"), r#"{ "aliases": { "libs": "./libs" } }"#).unwrap();
    let name = match reach {
        Reach::Alias => format!("@libs/lib{module}"),
        Reach::Relative => format!("./libs/lib{module}"),
    };
    std::fs::write(
        project.join("main.luau"),
        format!(
            "local m = require(\"{name}\")\nlocal n = 0\nfor _ in pairs(m) do n += 1 end\nprint(type(m), n > 0)\n"
        ),
    )
    .unwrap();
    let mut command = Command::new(neoc());
    command.args(["run", "--no-prompt"]);
    if allowed {
        command.args(["--allow", module]);
    }
    command
        .arg("main.luau")
        .current_dir(&project)
        .output()
        .unwrap_or_else(|e| panic!("cannot run NEOC {}: {e}", neoc().display()))
}

/// What a scenario's call did, from its one result line: `kind` is `raised`, `nil`, or what the expectation printed
/// (`value`, `equal`, `differs`), and `detail` the rest of the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub kind: String,
    pub detail: String,
}

impl Spec {
    /// State of the module's own steps, one value per type, created on first use.
    pub fn state<T: Default + Send + Sync + 'static>(&mut self) -> &mut T {
        self.state
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(T::default()))
            .downcast_mut()
            .expect("the state of a type is that type")
    }

    /// Runs the scenario's [`call`](Spec::call) in neoc and returns its one result line. The script binds the module
    /// to a local of its name and [`HELPERS`], calls the expression in `pcall` and prints `raised\t<error on one line>`,
    /// or `nil\t<err.message>` for a `nil, err` return; otherwise it runs `expect`, Luau that sees the result as
    /// `value` and prints the line itself.
    pub fn outcome(&self, expect: &str) -> Outcome {
        let call = self.call.as_deref().expect("a When step sets the call");
        let module = config().module.as_str();
        let script = format!(
            "local {module} = require(\"@{module}\")\n{HELPERS}\n\
             local ok, value, err = pcall(function() return {call} end)\n\
             if not ok then print(\"raised\\t\" .. (string.gsub(tostring(value), \"%s+\", \" \"))) return end\n\
             if value == nil then print(\"nil\\t\" .. tostring(if type(err) == \"table\" then err.message else err)) return end\n\
             {expect}\n"
        );
        let output = run_script(&script);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "neoc failed: {}\n{stdout}",
            String::from_utf8_lossy(&output.stderr)
        );
        let line = stdout.lines().last().unwrap_or_default();
        let (kind, detail) = line.split_once('\t').unwrap_or((line, ""));
        Outcome { kind: kind.to_owned(), detail: detail.to_owned() }
    }

    /// The call's result as `tostring` writes it, failing unless the call returned a value.
    pub fn value_text(&self) -> String {
        let outcome = self.outcome(r#"print("value\t" .. tostring(value))"#);
        assert_eq!(outcome.kind, "value", "expected a value, got {}: {}", outcome.kind, outcome.detail);
        outcome.detail
    }

    /// The message of the `nil, err` the call returned, failing on anything else or an empty message.
    pub fn message(&self) -> String {
        let outcome = self.outcome(r#"print("value\t" .. show(value))"#);
        assert_eq!(
            outcome.kind, "nil",
            "expected nil and a message, got {}: {}",
            outcome.kind, outcome.detail
        );
        assert!(!outcome.detail.is_empty() && outcome.detail != "nil", "the message is empty");
        outcome.detail
    }
}

/// Luau every scenario script has: `equal(a, b)`, deep equality of plain values, and `show(v)`, a value on one line
/// with keys sorted.
pub const HELPERS: &str = r#"
local function equal(a, b)
    if type(a) ~= type(b) then return false end
    if type(a) ~= "table" then return a == b end
    for k, v in pairs(a) do if not equal(v, b[k]) then return false end end
    for k in pairs(b) do if a[k] == nil then return false end end
    return true
end
local function show(v)
    if type(v) == "table" then
        local parts = {}
        for k, x in pairs(v) do parts[#parts + 1] = tostring(k) .. " = " .. show(x) end
        table.sort(parts)
        return "{ " .. table.concat(parts, ", ") .. " }"
    end
    if type(v) == "string" then return string.format("%q", v) end
    return tostring(v)
end
"#;

/// Luau source for a text, verbatim (a long string): `[==[...]==]`.
pub fn luau_text(text: &str) -> String {
    format!("[==[{text}]==]")
}

/// Luau for the inputs a Gherkin table cell cannot spell, which any module may name:
///
/// - `a table that contains itself`
/// - `data nested <N> levels deep`: N tables, each the `x` of the one before
/// - `empty text`
/// - `a string that is not UTF-8`
pub fn fixture(name: &str) -> Option<String> {
    if let Some(levels) = name.strip_prefix("data nested ").and_then(|rest| rest.strip_suffix(" levels deep"))
    {
        let levels: usize = levels.parse().ok()?;
        return Some(format!(
            "(function() local t = {{}} local c = t for _ = 1, {levels} do c.x = {{}} c = c.x end return t end)()"
        ));
    }
    Some(
        match name {
            "a table that contains itself" => "(function() local t = {} t.self = t return t end)()",
            "empty text" => r#""""#,
            "a string that is not UTF-8" => r#""\255""#,
            _ => return None,
        }
        .to_owned(),
    )
}

/// A step's Luau value: the [`fixture`] it names, or the text itself.
pub fn input(text: &str) -> String {
    fixture(text).unwrap_or_else(|| text.to_owned())
}

// ---------------------------------------------------------------- the kit's contract

const KIT: &str = "run the spec through the neoc module kit: docker run --rm -v \"$PWD:/work\" -v neoc-kit-cache:/cache \
                   ghcr.io/flying-dice/neoc-module-kit:<neoc> spec";

fn env_path(name: &str) -> PathBuf {
    std::env::var_os(name).map_or_else(|| panic!("{name} is not set: {KIT}"), PathBuf::from)
}

/// The neoc binary the kit hands over (`NEOC`).
///
/// A path with a directory in it (`./target/debug/neoc`) is made absolute here, once, since scenarios run neoc from
/// folders of their own; a bare command name (`neoc`) is still looked up on `PATH`.
pub fn neoc() -> PathBuf {
    command_path(env_path("NEOC"))
}

/// `path` as a command to run from another folder: absolute when it names a folder, as it stands when it is a bare name.
fn command_path(path: PathBuf) -> PathBuf {
    if path.is_relative() && path.components().count() > 1 {
        std::path::absolute(&path).unwrap_or(path)
    } else {
        path
    }
}

/// The module's kit.toml, read once by [`run`].
pub fn config() -> &'static Config {
    CONFIG.get().expect("neoc_module_spec::run reads the module's kit.toml first")
}

static CONFIG: OnceLock<Config> = OnceLock::new();

/// The built library under test (`SPEC_LIBRARY`), named `neoc-<name>.<ext>`.
pub fn library() -> &'static Path {
    static LIBRARY: OnceLock<PathBuf> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let library = env_path("SPEC_LIBRARY");
        assert!(library.is_file(), "SPEC_LIBRARY {} does not exist", library.display());
        let name = library.file_name().unwrap_or_default().to_string_lossy();
        let module = &config().module;
        assert!(
            name.starts_with(&format!("neoc-{module}.")),
            "SPEC_LIBRARY must be named neoc-{module}.<ext>, not {name}"
        );
        library
    })
}

/// A folder of this run's own, for scenario scripts and the rendered standard features: never beside the library.
pub fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("{}-spec-{}", config().module, std::process::id())).join(name);
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    dir
}

/// The folder of scenario scripts whose `.luaurc` aliases the module, `@<name>`, to `lib<name>` in a folder of this
/// run's own: a copy of the library under test there when `installed`, else nothing.
fn scripts(installed: bool) -> &'static Path {
    static FOLDERS: [OnceLock<PathBuf>; 2] = [OnceLock::new(), OnceLock::new()];
    FOLDERS[usize::from(installed)].get_or_init(|| {
        let module = &config().module;
        let (scripts, libraries) =
            if installed { ("scripts", "installed") } else { ("scripts-uninstalled", "uninstalled") };
        let libraries = scratch(libraries);
        if installed {
            let library = library();
            let ext = library.extension().unwrap_or_default().to_string_lossy();
            let copy = libraries.join(format!("lib{module}.{ext}"));
            std::fs::copy(library, &copy).unwrap_or_else(|e| panic!("{}: {e}", copy.display()));
        }
        let scripts = scratch(scripts);
        let target = libraries.join(format!("lib{module}")).to_string_lossy().replace('\\', "/");
        let config = serde_json::json!({ "aliases": { module.as_str(): target } });
        std::fs::write(scripts.join(".luaurc"), config.to_string())
            .unwrap_or_else(|e| panic!("{}: {e}", scripts.display()));
        scripts
    })
}

/// Runs a Luau script under neoc with the module installed and granted.
pub fn run_script(script: &str) -> Output {
    run_script_as(script, true, true)
}

/// Runs a Luau script under neoc with the module where its alias `@<name>` leads or not, and granted to the script or
/// not.
pub fn run_script_as(script: &str, installed: bool, allowed: bool) -> Output {
    run_script_with(script, installed, allowed, false)
}

/// [`run_script_as`], with `LUA_CPATH` naming the folder that holds the installed copy (`lib?.<ext>`) when
/// `with_lua_cpath`: the variable the retired bare-name lookup read, which no longer finds a library.
pub fn run_script_with(script: &str, installed: bool, allowed: bool, with_lua_cpath: bool) -> Output {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let folder = scripts(installed);
    let file = folder.join(format!("scenario{}.luau", COUNT.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&file, script).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let mut command = Command::new(neoc());
    command.args(["run", "--no-prompt"]);
    if allowed {
        command.args(["--allow", &config().module]);
    }
    if with_lua_cpath {
        let ext = library().extension().unwrap_or_default().to_string_lossy().into_owned();
        let libraries = scratch(if installed { "installed" } else { "uninstalled" });
        command.env("LUA_CPATH", format!("{}/lib?.{ext}", libraries.display()));
    } else {
        command.env_remove("LUA_CPATH");
    }
    command.arg(&file).output().unwrap_or_else(|e| panic!("cannot run NEOC {}: {e}", neoc().display()))
}

/// The bench report the kit wrote before running the spec (`SPEC_BENCH_REPORT`).
pub fn bench_report() -> &'static serde_json::Value {
    static REPORT: OnceLock<serde_json::Value> = OnceLock::new();
    REPORT.get_or_init(|| {
        let path = env_path("SPEC_BENCH_REPORT");
        let report = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        serde_json::from_str(&report).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    })
}

// ---------------------------------------------------------------- the run

/// The module's spec: reads its kit.toml (`<manifest_dir>/bench/kit.toml`, or `SPEC_CONFIG`), checks the kit's
/// variables, then runs the module's `features/` and the standard features in one cucumber run, `@kit` scenarios only
/// with a bench report. Exits with cucumber's verdict. Call it from the spec's `main` with
/// `env!("CARGO_MANIFEST_DIR")`.
pub fn run(manifest_dir: &str) {
    let manifest_dir = Path::new(manifest_dir);
    let config = Config::load(manifest_dir);
    if let Some(module) = std::env::var_os("SPEC_MODULE") {
        assert_eq!(
            module.to_string_lossy(),
            config.module,
            "SPEC_MODULE names another module than {}",
            config.path.display()
        );
    }
    let own = manifest_dir.join("features");
    CONFIG.set(config).unwrap_or_else(|_| panic!("neoc_module_spec::run runs once"));
    // Fail at once, before any scenario, when not run by the kit.
    neoc();
    library();
    let kit = std::env::var_os("SPEC_BENCH_REPORT").is_some();
    let standard = features::render(&own, kit.then(bench_report));
    futures::executor::block_on(
        Spec::cucumber::<PathBuf>().with_parser(features::Folders).fail_on_skipped().filter_run_and_exit(
            vec![own, standard],
            move |feature, _, scenario| {
                let tagged = |tags: &[String]| tags.iter().any(|t| t == "kit");
                kit || !(tagged(&feature.tags) || tagged(&scenario.tags))
            },
        ),
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_command_with_a_folder_is_made_absolute_and_a_bare_name_is_not() {
        assert!(super::command_path("./target/debug/neoc".into()).is_absolute());
        assert!(super::command_path("target/debug/neoc".into()).is_absolute());
        assert_eq!(super::command_path("neoc".into()), std::path::PathBuf::from("neoc"));
        let absolute = std::env::current_dir().unwrap().join("neoc");
        assert_eq!(super::command_path(absolute.clone()), absolute);
    }

    #[test]
    fn every_exact_abi_string_is_made_stale_and_nothing_else_moves() {
        let abi = neoc_module::ABI;
        let decoy = "neoc-module/1 luau/0.1 mlua/0.1.0";
        let file = format!("x\0{abi}\0mid\0{decoy}\0{abi}\0end");
        let stale = String::from_utf8(super::for_another_neoc(file.as_bytes())).unwrap();
        assert_eq!(stale.len(), file.len());
        assert_eq!(stale.matches(abi).count(), 0);
        assert!(stale.contains(decoy));
        assert_eq!(stale.matches("neoc-module/").count(), 3);
    }

    #[test]
    #[should_panic(expected = "does not carry the ABI string")]
    fn a_library_with_no_abi_string_is_not_made_stale() {
        super::for_another_neoc(b"neoc-module/1 luau/0.1 mlua/0.1.0\0");
    }

    #[test]
    fn fixtures_spell_what_a_table_cell_cannot() {
        assert!(super::fixture("data nested 3 levels deep").unwrap().contains("for _ = 1, 3 do"));
        assert_eq!(super::fixture("data nested many levels deep"), None);
        assert_eq!(super::input("empty text"), r#""""#);
        assert_eq!(super::input("{ 1, 2 }"), "{ 1, 2 }");
        assert_eq!(super::luau_text("a]]b"), "[==[a]]b]==]");
        assert!(super::fixture("a table that contains itself").unwrap().contains("t.self = t"));
        assert_eq!(super::fixture("a string that is not UTF-8").unwrap(), r#""\255""#);
    }
}
