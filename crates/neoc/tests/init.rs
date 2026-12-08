//! `neoc init` writes each kind of project, and each one works the way its README says: for the Rust kinds the test
//! drives cargo itself (`cargo build --release`, as the user would; neoc runs no cargo), then neoc runs what was built.
//! The scaffolds' `target` folders are links to one shared directory, so the first build compiles mlua and Luau and
//! the rest reuse them while each project's `.luaurc` alias still leads to the artifact where cargo's default puts it. The
//! projects are written inside this checkout (under `target/`), where the `neoc-module` dependency is a relative path.

// clippy's allow-*-in-tests covers #[test] functions only; this file's helpers are test code too, where a failed
// step should fail the test
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

use tempfile::tempdir;

const BIN: &str = env!("CARGO_BIN_EXE_neoc");

/// One cargo build at a time into the shared target directory.
static BUILDS: Mutex<()> = Mutex::new(());

fn shared_target() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/init-tests")
}

fn neoc(dir: &Path, args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// Runs `neoc args` in `dir`, which has to succeed; returns what it printed.
fn neoc_ok(dir: &Path, args: &[&str]) -> String {
    let out = neoc(dir, args);
    assert!(
        out.status.success(),
        "neoc {args:?}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A fresh directory inside the checkout: a project there depends on `neoc-module` by a relative path, as it does for
/// anyone who scaffolds in the repository (anywhere else it is the pinned git revision, which a local build has not pushed).
fn checkout_dir() -> tempfile::TempDir {
    let work = shared_target().join("work");
    fs::create_dir_all(&work).unwrap();
    tempfile::Builder::new().tempdir_in(work).unwrap()
}

/// A new project of `kind` in a folder called `folder` under a fresh directory.
fn init(kind: &str, folder: &str) -> (tempfile::TempDir, PathBuf) {
    let root = checkout_dir();
    let dir = root.path().join(folder);
    neoc_ok(root.path(), &["init", folder, "--kind", kind]);
    (root, dir)
}

/// What the README says: `cargo build --release` for the crate in `crate_dir` of the project, run from `from`.
fn cargo_build_release(crate_dir: &Path, from: &Path, manifest_path: bool) {
    let target = shared_target();
    fs::create_dir_all(&target).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target, crate_dir.join("target")).unwrap();
    let mut cargo = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    cargo.args(["build", "--release"]).current_dir(from);
    if manifest_path {
        cargo
            .arg("--manifest-path")
            .arg(crate_dir.join("Cargo.toml"));
    }
    let _one_build = BUILDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // not the test's own target directory or flags: a user has neither
    let status = cargo
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("RUSTFLAGS")
        .status()
        .unwrap();
    assert!(
        status.success(),
        "cargo build --release in {}",
        from.display()
    );
}

/// The crate's `target` link to the shared target folder replaced by a folder of its own that holds the library
/// `module` built there, as `cargo build --release` leaves it for a user, who has no shared target folder.
fn own_target(crate_dir: &Path, module: &str) {
    let file = format!(
        "lib{module}.{}",
        if cfg!(target_os = "macos") {
            "dylib"
        } else {
            "so"
        }
    );
    let built = fs::read(shared_target().join("release").join(&file)).unwrap();
    let target = crate_dir.join("target");
    fs::remove_file(&target).unwrap();
    fs::create_dir_all(target.join("release")).unwrap();
    fs::write(target.join("release").join(file), built).unwrap();
}

#[test]
fn an_app_runs_and_its_test_passes() {
    let (_root, dir) = init("app", "my-app");
    assert_eq!(neoc_ok(&dir, &["run", "main.luau"]), "hello from my-app");
    assert!(
        neoc_ok(&dir, &["run", "--allow", "@neoc/test", "greet.test.lua"]).contains("1 passed")
    );
}

#[test]
fn a_luau_lib_has_a_module_named_with_underscores_an_example_and_a_test() {
    let (_root, dir) = init("luau-lib", "my-lib");
    assert!(dir.join("my_lib.luau").is_file() && !dir.join("main.luau").exists());
    assert_eq!(neoc_ok(&dir, &["run", "example.luau"]), "hello, world");
    assert!(neoc_ok(&dir, &["run", "my_lib.test.lua"]).contains("1 passed"));
}

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn a_rust_lib_is_the_files_cargo_needs_and_its_example_runs_after_cargo_build() {
    let (_root, dir) = init("rust-lib", "my-native");
    let manifest = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
    // one identifier is the package, the library and the module
    assert!(
        manifest.contains("name = \"my_native\"") && !manifest.contains("my-native"),
        "{manifest}"
    );
    assert!(
        manifest.contains("crate-type = [\"cdylib\"]") && manifest.contains("\"module\""),
        "{manifest}"
    );
    // neoc's side of the build is files only: no build script, no copy step
    assert!(!dir.join("build.rs").exists() && dir.join(".cargo/config.toml").is_file());
    // the checkout's own `neoc-module`, by a path that leads there from the crate; and no lock file copied from it
    assert!(
        manifest.contains("path = \"../../../../../crates/neoc-module\""),
        "{manifest}"
    );
    assert!(!dir.join("Cargo.lock").exists());
    // `.luaurc` names cargo's output itself as the module's alias, the example requires it, and neoc.json only allows it
    assert_eq!(
        fs::read_to_string(dir.join(".luaurc")).unwrap().trim(),
        r#"{ "aliases": { "my_native": "./target/release/libmy_native" } }"#
    );
    assert!(
        fs::read_to_string(dir.join("example.luau"))
            .unwrap()
            .contains(r#"require("@my_native")"#)
    );
    assert_eq!(
        fs::read_to_string(dir.join("neoc.json")).unwrap().trim(),
        r#"{ "allow": ["my_native"] }"#
    );
    cargo_build_release(&dir, &dir, false);
    assert_eq!(
        neoc_ok(&dir, &["run", "example.luau"]),
        "hello, world\t0.1.0"
    );
}

#[test]
#[cfg_attr(
    windows,
    ignore = "native modules are not supported on Windows (004): mlua has no Luau module mode there"
)]
fn an_app_rust_runs_after_cargo_build_and_compiles_to_an_executable_that_needs_nothing() {
    let (root, dir) = init("app-rust", "my-app");
    cargo_build_release(&dir.join("rust"), &dir, true);
    assert_eq!(neoc_ok(&dir, &["run", "main.luau"]), "hello, my-app\t0.1.0");

    // no cargo in neoc compile: it packs what is built, and says so when something is not. It carries only what is
    // inside the app's folder, never through a link out of it, so the shared target folder is replaced by what a
    // build of the user's own leaves there
    own_target(&dir.join("rust"), "my_app");
    neoc_ok(&dir, &["compile"]);
    let exe = dir.join("my-app");
    assert!(exe.is_file());
    // from elsewhere, with no neoc.json and no target/, and the cache somewhere new
    let elsewhere = root.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let cache = tempdir().unwrap();
    let out = Command::new(&exe)
        .current_dir(&elsewhere)
        .env("XDG_CACHE_HOME", cache.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "hello, my-app\t0.1.0"
    );
}

#[test]
fn compile_refuses_a_native_module_that_is_not_built_and_says_how() {
    let (_root, dir) = init("app-rust", "unbuilt");
    let out = neoc(&dir, &["compile"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("no `require` of a path or an alias in the app reaches its library")
            && err.contains("cargo build --release")
            && err.contains("libunbuilt"),
        "{err}"
    );
    assert!(!dir.join("unbuilt").exists());
}

#[test]
fn init_refuses_to_overwrite_a_module_name_that_is_not_an_identifier_and_a_missing_kind() {
    let (root, dir) = init("app", "again");
    let out = neoc(root.path(), &["init", "again", "--kind", "app"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("not overwritten"));
    let out = neoc(root.path(), &["init", "fresh"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--kind"));
    assert!(dir.join("main.luau").is_file());
    for (name, why) in [("9lives", "starts with a digit"), ("fn", "keyword")] {
        let out = neoc(root.path(), &["init", name, "--kind", "rust-lib"]);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains(why), "{name}");
        assert!(!root.path().join(name).exists());
    }
}

/// What `neoc init` prints for a kind, scaffolded outside the checkout, where a Rust crate pins neoc-module to a tag
/// (a release build) or to this build's commit (a development build, which says that commit must be pushed).
fn scaffold_output(kind: &str) -> String {
    let root = tempdir().unwrap();
    neoc_ok(root.path(), &["init", "demo", "--kind", kind])
}

#[test]
fn a_development_builds_scaffold_says_the_commit_it_pins_must_be_pushed() {
    let development = env!("NEOC_RELEASE_TAG").is_empty() && !env!("NEOC_GIT_REV").is_empty();
    // a Rust crate pins neoc-module, and a Luau project the neoc-types package, to that commit
    for (kind, pinned) in [
        ("rust-lib", "neoc-module is pinned"),
        ("app-rust", "neoc-module is pinned"),
        ("app", "neoc-types is pinned"),
        ("luau-lib", "neoc-types is pinned"),
    ] {
        let out = scaffold_output(kind);
        assert_eq!(
            out.contains("Push that commit") && out.contains(pinned),
            development,
            "{kind}:\n{out}"
        );
    }
}

/// luau-lsp: the first on `PATH`, else `~/.local/bin/luau-lsp`, as the strict-mode check of the runtime's scripts
/// looks for it (`tooling/neoc-types/tests/strict_luau.rs`). `None` when it is not installed, unless
/// `NEOC_REQUIRE_LUAU_LSP` is set, which makes a missing luau-lsp a failure (a skipped check is not a pass).
fn luau_lsp() -> Option<PathBuf> {
    let found = std::env::var_os("PATH")
        .and_then(|path| {
            std::env::split_paths(&path)
                .map(|dir| dir.join("luau-lsp"))
                .find(|p| p.is_file())
        })
        .or_else(|| {
            let home = std::env::var_os("HOME")?;
            Some(Path::new(&home).join(".local/bin/luau-lsp")).filter(|p| p.is_file())
        });
    assert!(
        found.is_some() || std::env::var_os("NEOC_REQUIRE_LUAU_LSP").is_none(),
        "luau-lsp is not installed, and NEOC_REQUIRE_LUAU_LSP is set: a skipped check is not a pass"
    );
    found
}

/// Puts the repository's type definitions where the project's `.luaurc` aliases `neoc` to (its parent folder), as
/// `lute pkg install` would from the `neoc-types` dependency at this commit; returns that folder.
fn install_types(project: &Path) -> PathBuf {
    let luaurc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(project.join(".luaurc")).unwrap()).unwrap();
    let neoc = luaurc["aliases"]["neoc"].as_str().unwrap();
    let target = project.join(neoc).parent().unwrap().to_path_buf();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tooling/neoc-types/types");
    copy_tree(&source, &target);
    target
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy_tree(&path, &to.join(entry.file_name()));
        } else {
            fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

/// A Luau project `neoc init` writes is typed with nothing more to set up: luau-lsp, given only what the project holds
/// (its `.luaurc` aliases, the globals' definitions file its editor settings name, and the new solver they turn on, which
/// Lute's own definitions need), type-checks its scripts in strict
/// mode, `@neoc/*` and `@lute/*` included, and flags a script that uses a module's function wrongly.
#[test]
fn a_luau_project_is_typed_by_the_definitions_init_writes() {
    let Some(tool) = luau_lsp() else {
        eprintln!("init: luau-lsp is not installed; the typed project was not checked");
        return;
    };
    for kind in ["app", "luau-lib"] {
        let root = tempdir().unwrap();
        neoc_ok(root.path(), &["init", "proj", "--kind", kind]);
        let dir = root.path().join("proj");
        // what `lute pkg install` puts in place: the repository's type definitions, where `.luaurc` points
        let installed = install_types(&dir);
        let settings: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join(".vscode/settings.json")).unwrap())
                .unwrap();
        let globals = settings["luau-lsp.types.definitionFiles"]["neoc"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(dir.join(&globals), installed.join("globals.d.luau"));
        fs::write(
            dir.join("typed.luau"),
            "--!strict\nlocal fs = require(\"@neoc/fs\")\nlocal lfs = require(\"@lute/fs\")\n\
             local _ok: boolean = lfs.exists(\"x\")\nlocal _m: fs.Metadata? = nil\nlocal _a: { string } = _NEOC_ARGS or {}\n",
        )
        .unwrap();
        fs::write(
            dir.join("wrong.luau"),
            "--!strict\nlocal _n: number = require(\"@lute/fs\").exists(\"x\")\n",
        )
        .unwrap();
        let scripts: Vec<PathBuf> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "luau" || e == "lua"))
            .collect();
        let out = Command::new(&tool)
            .current_dir(&dir)
            .args([
                "analyze",
                "--formatter=plain",
                "--platform=standard",
                "--flag:LuauSolverV2=true",
            ])
            .arg(format!("--definitions:@neoc={globals}"))
            .args(&scripts)
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let errors: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("TypeError") || l.contains("SyntaxError"))
            .collect();
        assert!(
            errors.len() == 1 && errors[0].starts_with("wrong.luau:2:"),
            "{kind}: only the deliberate mistake is flagged:\n{text}"
        );
    }
}
