//! `require` of Luau files (`package.path`) and native libraries (through an alias or a path), driven through the `neoc`
//! binary.

// clippy's allow-*-in-tests covers #[test] functions only; this file's helpers are test code too, where a failed
// step should fail the test
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

use tempfile::tempdir;

mod common;

const BIN: &str = env!("CARGO_BIN_EXE_neoc");

fn write(dir: &Path, name: &str, src: &str) {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, src).unwrap();
}

fn neoc(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    Command::new(BIN)
        .args(args)
        .envs(env.iter().copied())
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// What the run printed, its lines ended with `\n` on every platform (Windows prints `\r\n`).
fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .replace("\r\n", "\n")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

// --- Luau files ---

#[test]
fn a_file_is_required_by_name_with_dots_as_folders_and_init() {
    let dir = tempdir().unwrap();
    write(dir.path(), "util.luau", "return { n = 1 }");
    write(dir.path(), "pkg/init.luau", "return { who = 'pkg' }");
    write(dir.path(), "a/b.luau", "return { who = 'a.b' }");
    write(
        dir.path(),
        "main.luau",
        "print(require('util').n, require('pkg').who, require('a.b').who)",
    );
    let out = neoc(dir.path(), &["run", "main.luau"], &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "1\tpkg\ta.b");
}

#[test]
fn a_module_requires_its_neighbours_by_name_whichever_folder_it_is_in() {
    let dir = tempdir().unwrap();
    write(dir.path(), "util.luau", "return 'util'");
    write(
        dir.path(),
        "app/local.luau",
        "return require('util') .. '+local'",
    );
    write(dir.path(), "main.luau", "print(require('app.local'))");
    let out = neoc(dir.path(), &["run", "main.luau"], &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "util+local");
}

#[test]
fn a_module_runs_once_and_every_require_sees_the_same_value() {
    let dir = tempdir().unwrap();
    write(dir.path(), "once.luau", "print('running')\nreturn {}");
    write(
        dir.path(),
        "main.luau",
        "local a = require('once')\nlocal b = require('once')\nprint(a == b)",
    );
    let out = neoc(dir.path(), &["run", "main.luau"], &[]);
    assert_eq!(stdout(&out), "running\ntrue");
}

#[test]
fn a_require_cycle_is_an_error() {
    let dir = tempdir().unwrap();
    write(dir.path(), "a.luau", "return require('b')");
    write(dir.path(), "b.luau", "return require('a')");
    write(dir.path(), "main.luau", "require('a')");
    let out = neoc(dir.path(), &["run", "main.luau"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("loop or previous error loading module 'a'"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_missing_module_lists_every_place_tried_and_lua_path_comes_first() {
    let dir = tempdir().unwrap();
    write(dir.path(), "main.luau", "require('nope')");
    let out = neoc(
        dir.path(),
        &["run", "main.luau"],
        &[("LUA_PATH", "vendor/?.luau;;")],
    );
    assert_eq!(out.status.code(), Some(1));
    let err = stderr(&out);
    for place in [
        "vendor/nope.luau",
        "./nope.luau",
        "./nope.lua",
        "./nope/init.luau",
    ] {
        assert!(err.contains(place), "{place} missing from {err}");
    }
    // a bare name is never looked for as a native library
    assert!(
        !err.contains("./nope.so") && !err.contains("./nope.dylib"),
        "{err}"
    );
    assert!(
        err.find("vendor/nope.luau") < err.find("./nope.luau"),
        "{err}"
    );
}

#[test]
fn lua_path_replaces_the_default_unless_it_has_a_double_semicolon_and_a_script_may_assign_it() {
    let dir = tempdir().unwrap();
    write(dir.path(), "vendor/v.luau", "return 'vendor'");
    write(dir.path(), "extra/e.luau", "return 'extra'");
    write(dir.path(), "here.luau", "return 'here'");
    write(
        dir.path(),
        "main.luau",
        "print(require('v'), require('e'), require('here'))",
    );
    let out = neoc(
        dir.path(),
        &["run", "main.luau"],
        &[("LUA_PATH", "./vendor/?.luau;./extra/?.luau;;")],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "vendor\textra\there");
    // without `;;` the default is gone
    write(dir.path(), "plain.luau", "print(pcall(require, 'here'))");
    let out = neoc(
        dir.path(),
        &["run", "plain.luau"],
        &[("LUA_PATH", "./vendor/?.luau")],
    );
    assert!(stdout(&out).starts_with("false"), "{}", stdout(&out));
    // and the loaders use the value the script gave it
    write(
        dir.path(),
        "assigned.luau",
        "package.path = './vendor/?.luau;' .. package.path\nprint(require('v'))",
    );
    assert_eq!(
        stdout(&neoc(dir.path(), &["run", "assigned.luau"], &[])),
        "vendor"
    );
}

#[test]
fn a_path_cannot_climb_above_the_folder_a_script_runs_in() {
    let dir = tempdir().unwrap();
    write(&dir.path().join("app"), "main.luau", "require('../secret')");
    write(dir.path(), "secret.luau", "print('escaped')");
    let out = neoc(&dir.path().join("app"), &["run", "main.luau"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        !String::from_utf8_lossy(&out.stdout).contains("escaped")
            && stderr(&out).contains("could not get parent of requiring context"),
        "{}",
        stderr(&out)
    );
}

// --- native libraries ---

const EXT: &str = if cfg!(target_os = "macos") {
    "dylib"
} else {
    "so"
};

/// Builds the fixture (`features` picks a variant that must be refused) once per variant and returns the library. It
/// is built from its own folder, as a user builds a module: that is where cargo reads the macOS link setting from.
fn fixture(features: &str) -> PathBuf {
    static BUILD: Mutex<()> = Mutex::new(());
    let _one_at_a_time = BUILD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = workspace
        .join("target/native-fixture")
        .join(if features.is_empty() { "ok" } else { features });
    // module mode has features the host build does not, so it is built apart, in a target directory of its own
    let mut build = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    build.args(["build", "--target-dir"]).arg(&target);
    // RUSTFLAGS (CI sets `-D warnings`) replaces the fixture's `.cargo/config.toml` rustflags, and with them the macOS
    // `-undefined dynamic_lookup` it needs to link, so the fixture is built as a user builds it, without them.
    build
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS");
    if !features.is_empty() {
        build.args(["--features", features]);
    }
    let status = build
        .current_dir(workspace.join("crates/neoc-module/tests/fixture"))
        .status()
        .unwrap();
    assert!(status.success(), "building the native fixture");
    target.join("debug").join(format!("libhello_native.{EXT}"))
}

/// The `.luaurc` that names the library `hello_native.<ext>` beside it as `@hello_native`.
const ALIAS: &str = r#"{ "aliases": { "hello_native": "./hello_native" } }"#;

/// A project with the fixture copied in as `hello_native.<ext>`, the alias to it, and a script that uses it.
fn native_project(features: &str, script: &str) -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    fs::copy(
        fixture(features),
        dir.path().join(format!("hello_native.{EXT}")),
    )
    .unwrap();
    write(dir.path(), ".luaurc", ALIAS);
    write(dir.path(), "main.luau", script);
    dir
}

const USES_NATIVE: &str = "local n = require('@hello_native')\nprint(n.greet('neoc'), n.add(2, 3), require('@hello_native') == n)";

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn a_native_module_is_denied_without_allow_and_loads_with_it() {
    let dir = native_project("", USES_NATIVE);
    let denied = neoc(dir.path(), &["run", "main.luau"], &[]);
    assert_eq!(denied.status.code(), Some(1));
    let err = stderr(&denied);
    assert!(
        err.contains("permission denied for module \"hello_native\"")
            && err.contains("--allow hello_native"),
        "{err}"
    );
    let ok = neoc(
        dir.path(),
        &["run", "--allow", "hello_native", "main.luau"],
        &[],
    );
    assert!(ok.status.success(), "{}", stderr(&ok));
    assert_eq!(stdout(&ok), "hello, neoc\t5\ttrue");
}

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn a_native_module_tells_an_empty_array_neoc_built_from_an_empty_table() {
    let script = "local n, json = require('@hello_native'), require('@neoc/json')\n\
                  local doc = json.object()\ndoc:set('list', json.array())\ndoc:set('map', json.object())\n\
                  local t = doc:to_table()\nprint(n.host_array(t.list), n.host_array(t.map), n.host_array({}))";
    let dir = native_project("", script);
    let out = neoc(
        dir.path(),
        &["run", "--allow", "hello_native,@neoc/json", "main.luau"],
        &[],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "true\tfalse\tfalse");
}

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn module_check_reads_a_library_and_names_its_abi_or_what_is_wrong() {
    let abi = neoc(Path::new("."), &["module", "abi"], &[]);
    assert!(
        abi.status.success() && stdout(&abi).starts_with("neoc-module/1 luau/"),
        "{}",
        stderr(&abi)
    );
    let dir = native_project("", "");
    let file = format!("hello_native.{EXT}");
    let ok = neoc(dir.path(), &["module", "check", &file], &[]);
    assert!(ok.status.success(), "{}", stderr(&ok));
    assert_eq!(stdout(&ok), stdout(&abi));
    let wrong_name = neoc(
        dir.path(),
        &["module", "check", &file, "--name", "other"],
        &[],
    );
    assert_eq!(wrong_name.status.code(), Some(1));
    assert!(
        stderr(&wrong_name).contains("has no `luaopen_other`"),
        "{}",
        stderr(&wrong_name)
    );
    let stale = native_project("stale-abi", "");
    let refused = neoc(stale.path(), &["module", "check", &file], &[]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(
        stderr(&refused).contains("built for `neoc-module/1 luau/1 mlua/0.0.0`"),
        "{}",
        stderr(&refused)
    );
    let version = neoc(Path::new("."), &["--version"], &[]);
    assert!(
        stdout(&version).ends_with(&format!("module ABI: {}", stdout(&abi))),
        "{}",
        stdout(&version)
    );
}

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn a_library_reached_by_a_relative_and_an_absolute_alias_is_one_module() {
    let dir = native_project("", "");
    fs::create_dir(dir.path().join("native")).unwrap();
    fs::rename(
        dir.path().join(format!("hello_native.{EXT}")),
        dir.path().join(format!("native/hello_native.{EXT}")),
    )
    .unwrap();
    let absolute = fs::canonicalize(dir.path().join("native")).unwrap();
    write(
        dir.path(),
        ".luaurc",
        &format!(
            r#"{{ "aliases": {{ "rel": "./native", "abs": {:?} }} }}"#,
            absolute.to_string_lossy()
        ),
    );
    write(
        dir.path(),
        "main.luau",
        "local a = require('@abs/hello_native')\nlocal b = require('@rel/hello_native')\nlocal c = require('./native/hello_native')\nprint(a == b, b == c)",
    );
    let out = neoc(
        dir.path(),
        &["run", "--allow", "hello_native", "main.luau"],
        &[],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "true\ttrue");
}

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn a_native_module_allowed_in_neoc_json_by_its_bare_name_loads() {
    let dir = native_project("", USES_NATIVE);
    write(dir.path(), "neoc.json", r#"{ "allow": ["hello_native"] }"#);
    let ok = neoc(dir.path(), &["run", "main.luau"], &[]);
    assert!(ok.status.success(), "{}", stderr(&ok));
}

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn a_bare_name_finds_no_library_and_says_how_to_alias_it() {
    let dir = native_project("", "return require('hello_native')");
    for env in [[].as_slice(), &[("LUA_CPATH", "./?.so;./?.dylib")]] {
        let out = neoc(
            dir.path(),
            &["run", "--allow", "hello_native", "main.luau"],
            env,
        );
        assert_eq!(out.status.code(), Some(1));
        // the help is wrapped to the terminal's width: compare its words
        let err = stderr(&out)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            err.contains("module 'hello_native' not found")
                && err.contains("it is not found by its bare name")
                && err.contains(r#"{ "aliases": { "hello_native":"#)
                && err.contains(r#"require("@hello_native")"#)
                && !err.contains(&format!("hello_native.{EXT}")),
            "{err}"
        );
    }
}

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn a_library_built_for_another_neoc_is_refused_with_both_versions() {
    let dir = native_project("stale-abi", USES_NATIVE);
    let out = neoc(
        dir.path(),
        &["run", "--allow", "hello_native", "main.luau"],
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    let err = stderr(&out);
    assert!(
        err.contains("built for `neoc-module/1 luau/1 mlua/0.0.0`")
            && err.contains("this neoc is `neoc-module/1 luau/")
            && err.contains("Rebuild it"),
        "{err}"
    );
}

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn a_library_that_is_not_a_neoc_module_is_refused() {
    let dir = native_project("no-abi", USES_NATIVE);
    let out = neoc(
        dir.path(),
        &["run", "--allow", "hello_native", "main.luau"],
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("is not a neoc module"),
        "{}",
        stderr(&out)
    );
}

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn a_native_module_prompts_with_its_file_and_always_writes_the_bare_name() {
    let dir = native_project("", USES_NATIVE);
    // `script` is not on every machine
    let Some(shown) = common::answer_prompt(dir.path(), &["run", "main.luau"], &[], "a") else {
        return;
    };
    assert!(
        shown.contains(&format!("native module hello_native (hello_native.{EXT})")),
        "{shown}"
    );
    let config = fs::read_to_string(dir.path().join("neoc.json")).unwrap_or_default();
    assert!(config.contains("\"hello_native\""), "{config}");
}

/// A zip that holds a native library is refused before anything runs or is asked, naming the library and what to do
/// instead: a package carries no native libraries (decision 041, NEOC-728), so nothing is extracted to the cache and no
/// grant brings it back.
#[test]
fn a_native_library_inside_a_zip_is_refused_with_what_to_do_instead() {
    use std::io::Write as _;
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let library = format!("target/release/libhello_native.{EXT}");
    for (path, body) in [
        ("neoc.json", b"{ \"allow\": [\"hello_native\"] }".as_slice()),
        ("main.luau", b"print('ran')".as_slice()),
        (library.as_str(), b"never loaded".as_slice()),
    ] {
        writer
            .start_file(path, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(body).unwrap();
    }
    let elsewhere = tempdir().unwrap();
    fs::write(
        elsewhere.path().join("app.zip"),
        writer.finish().unwrap().into_inner(),
    )
    .unwrap();
    let cache = tempdir().unwrap();
    let env = [("XDG_CACHE_HOME", cache.path().to_str().unwrap())];
    let refused = neoc(
        elsewhere.path(),
        &["run", "--allow", "hello_native", "app.zip"],
        &env,
    );
    assert_eq!(refused.status.code(), Some(1));
    let err = stderr(&refused)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        err.contains(&format!("app.zip holds the native library {library}"))
            && err.contains("a package (a folder, .zip or .tar.gz) carries no native libraries")
            && err.contains("neoc compile"),
        "{err}"
    );
    assert!(!stdout(&refused).contains("ran"));
    assert!(!cache.path().join("neoc/native").exists());
}

// --- a sealed app that carries a native library (Alpha acceptance A4) ---

/// A person's home for a sealed run: a cache, a config and a trust store of its own, and nothing from the machine's
/// environment. A run never asks, whatever is attached to the test's terminal.
struct SealedHome(tempfile::TempDir);

impl SealedHome {
    fn neoc(&self, cwd: &Path, args: &[&str]) -> Output {
        let home = self.0.path();
        let mut command = Command::new(BIN);
        command
            .current_dir(cwd)
            .env_clear()
            .stdin(Stdio::null())
            .env("HOME", home)
            .env("USERPROFILE", home)
            .env("XDG_CACHE_HOME", home.join("cache"))
            .env("XDG_CONFIG_HOME", home.join("config"));
        for keep in ["SystemRoot", "PATH"] {
            if let Some(value) = std::env::var_os(keep) {
                command.env(keep, value);
            }
        }
        match args.split_first() {
            Some((&"run", rest)) => command.args(["run", "--no-prompt"]).args(rest),
            _ => command.args(args),
        };
        command.output().unwrap()
    }
}

/// A clean Loom project: the manifest, an empty lock, the relative alias and the fixture beside it as `hello_native.<ext>`.
/// The entry prints `marker` first, so a refused run is shown to have run none of the app.
fn sealed_native_project(marker: &str) -> tempfile::TempDir {
    let dir = native_project("", &format!("print('{marker}')\n{USES_NATIVE}\n"));
    write(
        dir.path(),
        "loom.config.luau",
        &format!(
            "return {{\n\tpackage = {{ name = \"hello-native-app\", version = \"1.0.0\", dependencies = {{}} }},\n\tneoc = {{ runtime = \"{}\", entry = \"main.luau\", allow = {{ \"hello_native\" }} }},\n}}\n",
            env!("CARGO_PKG_VERSION")
        ),
    );
    write(dir.path(), "loom.lock.luau", "return {}");
    dir
}

/// The `built <file> (sha256 <digest>)` line of `neoc build`.
fn built_file(out: &Output) -> (String, String) {
    assert!(out.status.success(), "{}", stderr(out));
    let text = stdout(out);
    let line = text
        .strip_prefix("built ")
        .unwrap_or_else(|| panic!("{text}"));
    let (file, digest) = line.rsplit_once(" (sha256 ").unwrap();
    (file.to_owned(), digest.trim_end_matches(')').to_owned())
}

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn a_sealed_app_with_a_native_library_is_the_same_bytes_and_runs_from_nothing_but_the_archive() {
    use neoc_package::ntar::{App, Target, sha256_hex};
    const MARKER: &str = "THE NATIVE APP RAN";
    let target = Target::current().expect("tests run on a target an app is built for");
    let home = SealedHome(tempdir().unwrap());

    // two projects of the same inputs, built separately, are one archive byte for byte
    let (one, two) = (sealed_native_project(MARKER), sealed_native_project(MARKER));
    let (first, digest) = built_file(&home.neoc(one.path(), &["build", "--out", "dist"]));
    let (second, again) = built_file(&home.neoc(two.path(), &["build", "--out", "other"]));
    assert!(
        first.ends_with(&format!(
            "hello-native-app-1.0.0-{}.app.ntar",
            target.as_str()
        )),
        "{first}"
    );
    let bytes = fs::read(one.path().join(&first)).unwrap();
    assert_eq!(bytes, fs::read(two.path().join(&second)).unwrap());
    assert_eq!(
        (digest.as_str(), digest.as_str()),
        (again.as_str(), sha256_hex(&bytes).as_str())
    );
    let app = App::from_bytes(&bytes).unwrap();
    assert_eq!(app.label().target, target);
    assert!(
        app.files()
            .keys()
            .any(|name| name.starts_with("hello_native.")),
        "the library is carried: {:?}",
        app.files().keys().collect::<Vec<_>>()
    );

    // all that is left is the archive, run from a folder that holds neither the sources nor the library
    let shipped = tempdir().unwrap();
    let file = shipped.path().join(Path::new(&first).file_name().unwrap());
    fs::copy(one.path().join(&first), &file).unwrap();
    drop((one, two));
    let elsewhere = tempdir().unwrap();
    let file = file.to_str().unwrap();

    // a grant that is not given refuses the app before any of its code runs, whether none or another is given
    let fresh = SealedHome(tempdir().unwrap());
    for args in [
        vec!["run", file],
        vec!["run", "--allow", "@neoc/json", file],
    ] {
        let denied = fresh.neoc(elsewhere.path(), &args);
        assert!(!denied.status.success(), "it ran: {}", stdout(&denied));
        assert!(
            !stdout(&denied).contains(MARKER),
            "app code ran: {}",
            stdout(&denied)
        );
        let err = stderr(&denied)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            err.contains("hello_native") && err.contains("--allow"),
            "{err}"
        );
    }

    // given, the real library answers
    let ok = fresh.neoc(elsewhere.path(), &["run", "--allow", "hello_native", file]);
    assert!(ok.status.success(), "{}", stderr(&ok));
    assert_eq!(stdout(&ok), format!("{MARKER}\nhello, neoc\t5\ttrue"));
}
