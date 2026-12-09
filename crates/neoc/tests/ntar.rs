//! `neoc build` and `neoc run` of a sealed app, `<name>-<version>-<target>.app.ntar` (stories 033 and 034, design 009).
//!
//! Each test drives the built `neoc` with a home, a cache and a trust store of its own. The refusals check that nothing
//! of the app ran: the entry prints a marker first, and a refused app never prints it.

// clippy's allow-*-in-tests covers #[test] functions only; this file's helpers are test code too
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use neoc_package::ntar::{AppSpec, Compression, Target, seal, sha256_hex};
use tempfile::{TempDir, tempdir};

const BIN: &str = env!("CARGO_BIN_EXE_neoc");
const RELEASE: &str = env!("CARGO_PKG_VERSION");
const MARKER: &str = "THE APP RAN";

/// A person's home: the cache, the config and the trust store of the runs made in it.
struct Home(TempDir);

impl Home {
    fn new() -> Self {
        Self(tempdir().unwrap())
    }

    /// `neoc args` in `cwd`, with this home. A run never asks, whatever is attached to the test's terminal.
    fn neoc(&self, cwd: &Path, args: &[&str]) -> Output {
        let mut command = Command::new(BIN);
        command
            .current_dir(cwd)
            .env_clear()
            .env("HOME", self.0.path())
            .env("USERPROFILE", self.0.path())
            .env("XDG_CACHE_HOME", self.0.path().join("cache"))
            .env("XDG_CONFIG_HOME", self.0.path().join("config"));
        // the system folders a Windows process needs to start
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

    fn trust_file(&self, digest: &str) -> PathBuf {
        self.0
            .path()
            .join("config/neoc/trust")
            .join(format!("{digest}.json"))
    }

    fn unpacked(&self) -> PathBuf {
        self.0.path().join("cache/neoc/apps")
    }
}

fn out(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

/// What stderr said, on one line: a diagnostic's frame (`×`, `│`) and where it wraps depend on the terminal.
fn err(output: &Output) -> String {
    let text = String::from_utf8_lossy(&output.stderr).replace(['│', '×'], " ");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn ok(output: &Output) -> String {
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        out(output),
        err(output)
    );
    out(output)
}

fn refused(output: &Output) -> String {
    assert!(!output.status.success(), "it ran: {}", out(output));
    assert!(
        !out(output).contains(MARKER),
        "app code ran: {}",
        out(output)
    );
    err(output)
}

fn put(dir: &Path, files: &[(&str, &str)]) {
    for (path, body) in files {
        let file = dir.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, body).unwrap();
    }
}

fn manifest(neoc: &str) -> String {
    format!(
        "return {{\n\tpackage = {{ name = \"demo\", version = \"1.2.3\", dependencies = {{ Outer = {{ rev = \"v1\", source = \"x\", sourceKind = \"github\" }} }} }},\n\tneoc = {{ runtime = \"{RELEASE}\", entry = \"main.luau\", {neoc} }},\n}}\n"
    )
}

const ALL_TARGETS: &str = r#"allow = { "@neoc/json" }, targets = { "linux_x64", "linux_arm64", "macos_arm64", "windows_x64" }"#;

/// The layout `lute pkg install` writes for a direct dependency (`Outer`, entered at `src/init.luau`) and its
/// transitive one (`Inner`, entered at `init.luau`), beside each other, and the lock that records both.
const LOCK: &str = r#"return {
  version = 2,
  dependencies = {
    ["Outer@v1"] = { installPath = "Packages/Outer@v1", name = "Outer", rev = "v1", dependencies = { Inner = "Inner@v1" } },
    ["Inner@v1"] = { installPath = "Packages/Inner@v1", name = "Inner", rev = "v1", dependencies = {} },
  },
  packages = {"Outer@v1"},
}
"#;

/// A pure-Luau app with an entry, its own module, a direct and a transitive package by alias, an asset, and tests and
/// documentation inside the package that the app does not carry.
fn app(dir: &Path, neoc: &str) {
    put(
        dir,
        &[
            ("loom.config.luau", &manifest(neoc)),
            ("loom.lock.luau", LOCK),
            (
                ".luaurc",
                r#"{ "aliases": { "outer": "./Packages/Outer@v1/src", "inner": "./Packages/Inner@v1" } }"#,
            ),
            (
                "main.luau",
                "local json = require('@neoc/json')\nlocal outer = require('@outer')\nlocal greet = require('./lib/greet')\n\
                 print('outer', outer.name, outer.inner)\nprint('greet', greet.hello('world'))\nprint('json', json.object() ~= nil)\n\
                 print('alias from the working directory', (pcall(require, '@evil')))\n\
                 print('bare name from the working directory', (pcall(require, 'evil')))\n\
                 print('fs without a grant', (pcall(require, '@neoc/fs')))\nprint('args', select(2, ...))\n",
            ),
            (
                "lib/greet.luau",
                "return { hello = function(name) return 'hello ' .. name end }",
            ),
            ("assets/notes.txt", "an asset the app carries\n"),
            (
                "Packages/Outer@v1/src/init.luau",
                "local inner = require('@inner')\nreturn { name = 'outer', inner = inner.name }",
            ),
            (
                "Packages/Outer@v1/src/outer.test.luau",
                "require('@neoc/nonesuch')",
            ),
            ("Packages/Outer@v1/README.md", "docs"),
            ("Packages/Inner@v1/init.luau", "return { name = 'inner' }"),
        ],
    );
}

/// What the app prints from its sources and from its sealed archive, with `--allow @neoc/json`.
const EXPECTED: &str = "outer\touter\tinner\ngreet\thello world\njson\ttrue\nalias from the working directory\tfalse\n\
                        bare name from the working directory\tfalse\nfs without a grant\tfalse\nargs\ta\tb\n";

/// The `built <file> (sha256 <digest>)` lines of `neoc build`.
fn built(output: &Output) -> Vec<(PathBuf, String)> {
    out(output)
        .lines()
        .map(|line| {
            let line = line
                .strip_prefix("built ")
                .unwrap_or_else(|| panic!("{line}"));
            let (file, digest) = line.rsplit_once(" (sha256 ").unwrap();
            (PathBuf::from(file), digest.trim_end_matches(')').to_owned())
        })
        .collect()
}

fn other_than_here() -> &'static str {
    // a target that is not this machine's, which the sealed app is refused on
    if Target::current() == Some(Target::WindowsX64) {
        "linux_x64"
    } else {
        "windows_x64"
    }
}

#[test]
fn the_same_inputs_give_the_same_bytes_for_every_target_and_a_pure_luau_app_builds_for_windows() {
    let project = tempdir().unwrap();
    app(project.path(), ALL_TARGETS);
    let home = Home::new();
    let first = built(&home.neoc(project.path(), &["build", "--out", "one"]));
    let again = built(&home.neoc(project.path(), &["build", "--out", "two"]));
    let names: Vec<String> = first
        .iter()
        .map(|(file, _)| file.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        [
            "demo-1.2.3-linux_arm64.app.ntar",
            "demo-1.2.3-linux_x64.app.ntar",
            "demo-1.2.3-macos_arm64.app.ntar",
            "demo-1.2.3-windows_x64.app.ntar"
        ]
    );
    for ((one, digest), (two, again_digest)) in first.iter().zip(&again) {
        let (a, b) = (
            fs::read(project.path().join(one)).unwrap(),
            fs::read(project.path().join(two)).unwrap(),
        );
        assert_eq!(a, b, "{one:?} is not byte-identical when built again");
        assert_eq!(digest, again_digest);
        assert_eq!(*digest, sha256_hex(&a));
    }
    // the same bytes whatever the folder or the order the files were written in
    let copy = tempdir().unwrap();
    app(copy.path(), ALL_TARGETS);
    let third = built(&home.neoc(copy.path(), &["build", "--out", "three"]));
    assert_eq!(
        third.iter().map(|(_, d)| d).collect::<Vec<_>>(),
        first.iter().map(|(_, d)| d).collect::<Vec<_>>()
    );
    // compressed, the app is the same app
    let zipped = built(&home.neoc(
        project.path(),
        &["build", "--gzip", "--target", "linux_x64", "--out", "four"],
    ));
    assert!(
        zipped[0]
            .0
            .to_string_lossy()
            .ends_with("demo-1.2.3-linux_x64.app.ntar.gz")
    );
    assert_eq!(zipped[0].1, first[1].1);
    // what is carried: the app's files, the packages' Luau and aliases, never the lock, the tests or the docs
    let archive =
        neoc_package::ntar::App::from_bytes(&fs::read(project.path().join(&first[1].0)).unwrap())
            .unwrap();
    let carried: Vec<&str> = archive.files().keys().map(String::as_str).collect();
    assert_eq!(
        carried,
        [
            ".luaurc",
            "Packages/Inner@v1/init.luau",
            "Packages/Outer@v1/src/init.luau",
            "assets/notes.txt",
            "lib/greet.luau",
            "loom.config.luau",
            "main.luau"
        ]
    );
    let label = archive.label();
    assert_eq!(
        (label.name.as_str(), label.version.as_str(), label.target),
        ("demo", "1.2.3", Target::LinuxX64)
    );
    assert_eq!(label.entry, "main.luau");
    assert_eq!(label.allow, ["@neoc/json"]);
    assert_eq!(
        label.builtins.get("@neoc/json").map(Vec::as_slice),
        Some(&["app".to_owned()][..])
    );
    assert!(!label.builtins.contains_key("@neoc/nonesuch"));
}

#[test]
fn a_sealed_app_prints_what_its_sources_print_from_a_folder_with_neither_the_sources_nor_a_network()
{
    let project = tempdir().unwrap();
    app(project.path(), "allow = { \"@neoc/json\" }");
    let home = Home::new();
    let source = ok(&home.neoc(
        project.path(),
        &["run", "--allow", "@neoc/json", "main.luau", "a", "b"],
    ));
    assert_eq!(source, EXPECTED);

    let target = Target::current().expect("tests run on a target an app is built for");
    let made = built(&home.neoc(project.path(), &["build", "--out", "elsewhere/dist"]));
    assert_eq!(
        made.len(),
        1,
        "the manifest names no target: this machine's is built"
    );
    let archive = tempdir().unwrap();
    let file = archive.path().join(made[0].0.file_name().unwrap());
    assert!(file.to_string_lossy().contains(target.as_str()));
    fs::copy(project.path().join(&made[0].0), &file).unwrap();
    // an unrelated folder that holds what would capture a lookup of the working directory
    let here = tempdir().unwrap();
    put(
        here.path(),
        &[
            ("evil.luau", "return 'from the working directory'"),
            (".luaurc", r#"{ "aliases": { "evil": "./evil" } }"#),
            ("neoc.json", r#"{ "allow": ["@neoc/fs", "@neoc/json"] }"#),
        ],
    );
    drop(project); // the sources are gone
    let run = |home: &Home| {
        home.neoc(
            here.path(),
            &[
                "run",
                "--allow",
                "@neoc/json",
                file.to_str().unwrap(),
                "a",
                "b",
            ],
        )
    };
    let sealed = ok(&run(&home));
    assert_eq!(
        sealed, EXPECTED,
        "the sealed app prints what the sources printed"
    );
    // unpacked once, to a folder named for the digest
    let folders: Vec<_> = fs::read_dir(home.unpacked())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(folders, [std::ffi::OsString::from(&made[0].1)]);
    // the second run reads the same unpacked folder, and a compressed copy is the same app: no second folder
    assert_eq!(ok(&run(&home)), EXPECTED);
    assert_eq!(fs::read_dir(home.unpacked()).unwrap().count(), 1);
}

#[test]
fn a_refused_app_runs_none_of_its_code() {
    let project = tempdir().unwrap();
    let marker = format!("print('{MARKER}')\n");
    let home = Home::new();
    let build = |dir: &Path, main: &str, extra: &str, target: &str| {
        put(
            dir,
            &[
                (
                    "loom.config.luau",
                    &manifest(&format!("allow = {{}}, {extra}")),
                ),
                ("main.luau", main),
                ("loom.lock.luau", "return {}"),
            ],
        );
        put(dir, &[("Packages/Outer@v1/init.luau", "return 1")]);
        let output = home.neoc(dir, &["build", "--target", target, "--out", "dist"]);
        built(&output).remove(0).0
    };
    let there = other_than_here();
    let wrong_target = build(project.path(), &marker, "", there);
    let message = refused(&home.neoc(project.path(), &["run", wrong_target.to_str().unwrap()]));
    assert!(
        message.contains(&format!("this is a {there} app; this machine is ")),
        "{message}"
    );

    let here = Target::current().unwrap().as_str();
    // a built-in module only NeoCloud provides, and one nothing provides
    let cloud = build(
        project.path(),
        &format!("{marker}require('@neocloud/http')"),
        "",
        here,
    );
    let message = refused(&home.neoc(project.path(), &["run", cloud.to_str().unwrap()]));
    assert!(message.contains("this app needs @neocloud/http (used by app), which this runtime does not provide: `@neocloud/*` modules are `NeoCloud`'s platform modules"), "{message}");
    let typo = build(
        project.path(),
        &format!("{marker}require('@neoc/nonesuch')"),
        "",
        here,
    );
    let message = refused(&home.neoc(project.path(), &["run", typo.to_str().unwrap()]));
    assert!(
        message.contains("this app needs @neoc/nonesuch (used by app), which no runtime provides"),
        "{message}"
    );

    // another native ABI than this runtime's, as NeoCloud's nodes and `neoc run` both read it
    let other_abi = seal(AppSpec {
        name: "demo".into(),
        version: "1.0.0".into(),
        target: Target::current().unwrap(),
        runtime: "9.9.9".into(),
        abi: "neoc-module/1 luau/1 mlua/0.0.1".into(),
        entry: "main.luau".into(),
        allow: vec![],
        files: vec![("main.luau".into(), marker.clone().into_bytes())],
        natives: vec![],
        deprecated: std::collections::BTreeSet::new(),
        compression: Compression::None,
    })
    .unwrap();
    let abi_file = project.path().join(&other_abi.file_name);
    fs::write(&abi_file, &other_abi.bytes).unwrap();
    let message = refused(&home.neoc(project.path(), &["run", abi_file.to_str().unwrap()]));
    assert!(
        message.contains("this app needs native ABI 'neoc-module/1 luau/1 mlua/0.0.1'"),
        "{message}"
    );

    // a package to install, a damaged archive, a changed file
    let lib = project.path().join("demo-1.0.0.lib.ntar");
    fs::write(&lib, b"anything").unwrap();
    let message = refused(&home.neoc(project.path(), &["run", lib.to_str().unwrap()]));
    assert!(
        message.contains("is a package to install, not an app to run"),
        "{message}"
    );
    let mut changed = other_abi.bytes.clone();
    let at = changed
        .windows(MARKER.len())
        .position(|w| w == MARKER.as_bytes())
        .unwrap();
    changed[at] = b'X';
    fs::write(&abi_file, &changed).unwrap();
    let message = refused(&home.neoc(project.path(), &["run", abi_file.to_str().unwrap()]));
    assert!(message.contains("does not match its sha256"), "{message}");
}

#[test]
fn what_an_app_requests_is_not_what_it_is_granted() {
    let project = tempdir().unwrap();
    put(
        project.path(),
        &[
            ("loom.config.luau", &manifest("allow = { \"@neoc/json\" }")),
            ("loom.lock.luau", "return {}"),
            (
                "main.luau",
                &format!(
                    "print('{MARKER}')\nlocal json = require('@neoc/json')\nprint('json', json.object() ~= nil)\n"
                ),
            ),
            ("Packages/Outer@v1/init.luau", "return 1"),
        ],
    );
    let home = Home::new();
    let made = built(&home.neoc(project.path(), &["build", "--out", "dist"]));
    let (file, digest) = (project.path().join(&made[0].0), &made[0].1);
    let elsewhere = tempdir().unwrap();
    // an `neoc.json` in the working directory does not grant what the app asks for
    put(
        elsewhere.path(),
        &[("neoc.json", r#"{ "allow": ["@neoc/json"] }"#)],
    );
    let run = |args: &[&str]| {
        let mut all = vec!["run"];
        all.extend_from_slice(args);
        all.push(file.to_str().unwrap());
        home.neoc(elsewhere.path(), &all)
    };
    let message = refused(&run(&[]));
    // the diagnostic wraps where the terminal's width says, even inside a name
    let squeezed = message.replace(' ', "");
    assert!(
        squeezed.contains("askstoload@neoc/json,andthereisnobodytoask")
            && squeezed.contains("--allow@neoc/json"),
        "{message}"
    );
    assert!(
        !home.trust_file(digest).exists(),
        "a refusal remembers nothing"
    );
    // the command line grants
    assert!(ok(&run(&["--allow", "@neoc/json"])).contains("json\ttrue"));
    assert!(ok(&run(&["-A"])).contains("json\ttrue"));
    // an answer remembered for the archive's digest grants, and the compressed copy is the same archive
    fs::create_dir_all(home.trust_file(digest).parent().unwrap()).unwrap();
    fs::write(home.trust_file(digest), r#"{ "allow": ["@neoc/json"] }"#).unwrap();
    assert!(ok(&run(&[])).contains("json\ttrue"));
    let zipped = built(&home.neoc(project.path(), &["build", "--gzip", "--out", "zipped"]));
    assert_eq!(&zipped[0].1, digest);
    let zip = project.path().join(&zipped[0].0);
    assert!(
        ok(&home.neoc(elsewhere.path(), &["run", zip.to_str().unwrap()])).contains("json\ttrue")
    );
    // an app cannot name a module the runtime does not know as its request
    let seal_with = |allow: &str| {
        let sealed = seal(AppSpec {
            name: "g".into(),
            version: "1".into(),
            target: Target::current().unwrap(),
            runtime: RELEASE.into(),
            abi: neoc_abi_string(&home, elsewhere.path()),
            entry: "main.luau".into(),
            allow: vec![allow.into()],
            files: vec![("main.luau".into(), marker().into_bytes())],
            natives: vec![],
            deprecated: std::collections::BTreeSet::new(),
            compression: Compression::None,
        })
        .unwrap();
        let path = elsewhere.path().join(&sealed.file_name);
        fs::write(&path, &sealed.bytes).unwrap();
        path
    };
    let typo = seal_with("@neoc/jsn");
    let message = refused(&home.neoc(elsewhere.path(), &["run", "-A", typo.to_str().unwrap()]));
    assert!(
        message.contains("@neoc/jsn") && message.contains("@neoc/json"),
        "{message}"
    );
}

fn marker() -> String {
    format!("print('{MARKER}')\n")
}

/// This neoc's native ABI, as `neoc module abi` prints it.
fn neoc_abi_string(home: &Home, cwd: &Path) -> String {
    out(&home.neoc(cwd, &["module", "abi"])).trim().to_owned()
}

#[test]
#[allow(clippy::too_many_lines)] // one project, each way a build can be stopped
fn a_build_names_what_stops_it_and_writes_nothing() {
    let home = Home::new();
    let build = |project: &Path, args: &[&str]| {
        let mut all = vec!["build", "--out", "dist"];
        all.extend_from_slice(args);
        home.neoc(project, &all)
    };
    let fails = |project: &Path, args: &[&str], says: &str| {
        let output = build(project, args);
        assert!(!output.status.success(), "built: {}", out(&output));
        assert!(
            err(&output).contains(says),
            "wanted '{says}' in: {}",
            err(&output)
        );
        assert!(
            !project.join("dist").exists(),
            "a refused build writes nothing"
        );
    };

    let project = tempdir().unwrap();
    app(project.path(), ALL_TARGETS);
    // not a project, not this release, not a target
    let empty = tempdir().unwrap();
    fails(empty.path(), &[], "loom.config.luau");
    fails(
        project.path(),
        &["--project", empty.path().to_str().unwrap()],
        "loom.config.luau",
    );
    put(
        project.path(),
        &[(
            "loom.config.luau",
            &manifest(ALL_TARGETS).replace(RELEASE, "0.0.1"),
        )],
    );
    fails(
        project.path(),
        &[],
        &format!("targets neoc 0.0.1; this is neoc {RELEASE}"),
    );
    put(
        project.path(),
        &[("loom.config.luau", &manifest("targets = { \"linux_x64\" }"))],
    );
    fails(
        project.path(),
        &["--target", "macos_arm64"],
        "macos_arm64 is not one of the targets",
    );
    fails(
        project.path(),
        &["--target", "beos"],
        "'beos' is not a target",
    );
    put(
        project.path(),
        &[("loom.config.luau", &manifest("target = { \"linux_x64\" }"))],
    );
    fails(project.path(), &[], "neoc.target is not a field neoc reads");
    // a manifest that runs code or holds none
    put(
        project.path(),
        &[("loom.config.luau", "return require('@lute/fs')")],
    );
    fails(project.path(), &[], "attempt to call a nil value");
    put(project.path(), &[("loom.config.luau", "while true do end")]);
    fails(project.path(), &[], "2 seconds");

    // what the installer wrote is whole, the aliases lead somewhere, the entry is there
    let whole = tempdir().unwrap();
    app(whole.path(), ALL_TARGETS);
    fs::remove_dir_all(whole.path().join("Packages/Inner@v1")).unwrap();
    fails(
        whole.path(),
        &[],
        "Packages/Inner@v1 is not installed: run lute pkg install",
    );
    let aliased = tempdir().unwrap();
    app(aliased.path(), ALL_TARGETS);
    put(
        aliased.path(),
        &[(
            ".luaurc",
            r#"{ "aliases": { "outer": "./Packages/Outer@v1/src", "simd": "./native/simd" } }"#,
        )],
    );
    fails(
        aliased.path(),
        &[],
        "alias 'simd' leads to ./native/simd, which is not in the project",
    );
    put(
        aliased.path(),
        &[(".luaurc", r#"{ "aliases": { "up": "../shared" } }"#)],
    );
    fails(aliased.path(), &[], "outside the project");
    let entry = tempdir().unwrap();
    app(entry.path(), ALL_TARGETS);
    fs::remove_file(entry.path().join("main.luau")).unwrap();
    fails(
        entry.path(),
        &[],
        "neoc.entry names main.luau, which is not in the project",
    );
}

#[test]
fn a_native_library_is_checked_for_each_target_before_anything_is_written() {
    let home = Home::new();
    let project = tempdir().unwrap();
    app(project.path(), ALL_TARGETS);
    // a library that is not one: for another target it is taken from a file with its sha256
    let library = b"this is not a native library".to_vec();
    put(
        project.path(),
        &[(
            ".luaurc",
            r#"{ "aliases": { "outer": "./Packages/Outer@v1/src", "inner": "./Packages/Inner@v1", "fast": "./native/fast" } }"#,
        )],
    );
    // the explicit source sits outside the project: it is where the library comes from, not a file of the app
    let sources = tempdir().unwrap();
    let given = sources.path().join("fast-source.so");
    fs::write(&given, &library).unwrap();
    let sum = sha256_hex(&library);
    // the project's own library carries this machine's suffix
    let host_extension = Target::current().unwrap().library_extension();
    let fails = |args: &[&str], says: &str| {
        let mut all = vec!["build", "--out", "dist"];
        all.extend_from_slice(args);
        let output = home.neoc(project.path(), &all);
        assert!(!output.status.success(), "built: {}", out(&output));
        assert!(
            err(&output).contains(says),
            "wanted '{says}' in: {}",
            err(&output)
        );
        assert!(
            !project.path().join("dist").exists(),
            "a refused build writes nothing"
        );
    };
    // the project's own library is this machine's only; windows takes none (decision 009)
    fs::create_dir_all(project.path().join("native")).unwrap();
    fs::write(
        project.path().join(format!("native/fast.{host_extension}")),
        &library,
    )
    .unwrap();
    fails(
        &["--target", "windows_x64"],
        "fast: native modules are not supported on Windows (decision 009)",
    );
    // a package with no binary for the target names it and the targets it has
    let here = Target::current().unwrap();
    let there = if here == Target::LinuxArm64 {
        "macos_arm64"
    } else {
        "linux_arm64"
    };
    fails(
        &["--target", there],
        &format!("fast has no binary for {there} (it has: {})", here.as_str()),
    );
    // a given library needs its sha256, and the sha256 must be the file's
    let native = format!(
        "{there}:native/fast.{}={}",
        Target::parse(there).unwrap().library_extension(),
        given.display()
    );
    fails(&["--target", there, "--native", &native], "give its sha256");
    let wrong = format!(
        "{there}:native/fast.{}={}",
        Target::parse(there).unwrap().library_extension(),
        "0".repeat(64)
    );
    fails(
        &["--target", there, "--native", &native, "--sha256", &wrong],
        "checksum does not match the sha256 given for it",
    );
    // a file that is not a library for the target is refused by what it is
    let pin = format!(
        "{there}:native/fast.{}={sum}",
        Target::parse(there).unwrap().library_extension()
    );
    fails(
        &["--target", there, "--native", &native, "--sha256", &pin],
        "native library",
    );
    // the machine's own library is pinned when the developer gives a sha256 for it, whatever it is
    if here.supports_native() {
        let pin_here = format!(
            "{}:native/fast.{}={}",
            here.as_str(),
            here.library_extension(),
            "1".repeat(64)
        );
        fails(
            &["--target", here.as_str(), "--sha256", &pin_here],
            "checksum does not match the sha256 given for it",
        );
    }
    fails(
        &[
            "--target",
            there,
            "--sha256",
            &format!("{there}:native/other.so={sum}"),
        ],
        "there is no native library there",
    );
}

/// Runs `neoc args` under a pseudo-terminal (`script`) in `dir`, types `answer` at its first prompt and returns what it
/// showed; `None` when `script` is not on this machine. Bounded: the input is closed a few seconds after the answer,
/// which ends the session whether or not `script` would have waited for it, so a run that does not end cannot hang the
/// test (a run that is slower than that shows what it had printed).
fn answer_at_a_terminal(
    dir: &Path,
    args: &[&str],
    env: &[(&str, &str)],
    answer: &str,
) -> Option<String> {
    use std::io::Write as _;
    use std::process::Stdio;
    let mut command = Command::new("script");
    if cfg!(target_os = "linux") {
        // util-linux's `script` runs a command only with `-c` (the BSD form below starts a shell and waits on it)
        let quoted: Vec<String> = std::iter::once(BIN)
            .chain(args.iter().copied())
            .map(|word| format!("'{}'", word.replace('\'', "'\\''")))
            .collect();
        command.args(["-q", "-e", "-c", &quoted.join(" "), "/dev/null"]);
    } else {
        command.args(["-q", "/dev/null", BIN]).args(args);
    }
    let mut child = command
        .envs(env.iter().copied())
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    std::thread::sleep(std::time::Duration::from_millis(1500));
    stdin
        .write_all(
            format!(
                "{answer}
"
            )
            .as_bytes(),
        )
        .ok()?;
    std::thread::sleep(std::time::Duration::from_secs(5));
    drop(stdin);
    let output = child.wait_with_output().ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// At a terminal one prompt lists what the app requests. "Once" grants for the run and records nothing; "always" is
/// kept in the trust store under the digest, so the same app, compressed or not, is not asked again.
#[test]
fn a_request_is_confirmed_once_at_a_terminal_and_remembered_for_the_digest() {
    let project = tempdir().unwrap();
    put(
        project.path(),
        &[
            ("loom.config.luau", &manifest("allow = { \"@neoc/json\" }")),
            ("loom.lock.luau", "return {}"),
            (
                "main.luau",
                "local json = require('@neoc/json')\nprint('json', json.object() ~= nil)\n",
            ),
            ("Packages/Outer@v1/init.luau", "return 1"),
        ],
    );
    let home = Home::new();
    let made = built(&home.neoc(project.path(), &["build", "--out", "dist"]));
    let file = project.path().join(&made[0].0);
    let zipped = built(&home.neoc(project.path(), &["build", "--gzip", "--out", "zipped"]));
    let zip = project.path().join(&zipped[0].0);
    let elsewhere = tempdir().unwrap();
    let (cache, config) = (home.0.path().join("cache"), home.0.path().join("config"));
    let env = [
        ("HOME", home.0.path().to_str().unwrap()),
        ("XDG_CACHE_HOME", cache.to_str().unwrap()),
        ("XDG_CONFIG_HOME", config.to_str().unwrap()),
    ];
    // `script` is not on every machine
    let Some(shown) = answer_at_a_terminal(
        elsewhere.path(),
        &["run", file.to_str().unwrap()],
        &env,
        "o",
    ) else {
        return;
    };
    assert!(
        shown.contains("asks to load these modules") && shown.contains("    @neoc/json"),
        "{shown}"
    );
    assert!(
        shown.contains("json\ttrue") || shown.contains("json true"),
        "{shown}"
    );
    assert!(
        !home.trust_file(&made[0].1).exists(),
        "once records nothing"
    );
    let shown = answer_at_a_terminal(
        elsewhere.path(),
        &["run", file.to_str().unwrap()],
        &env,
        "a",
    )
    .unwrap();
    assert!(shown.contains("neoc/trust/"), "{shown}");
    assert!(
        home.trust_file(&made[0].1).is_file(),
        "always is kept for the digest"
    );
    // the same app compressed is not asked again
    assert!(
        ok(&home.neoc(elsewhere.path(), &["run", zip.to_str().unwrap()])).contains("json\ttrue")
    );
}

/// A small pure-Luau project with a package installed as `Packages/Outer@v1`, whose entry is `main`.
fn small(dir: &Path, neoc: &str, main: &str) {
    put(
        dir,
        &[
            ("loom.config.luau", &manifest(neoc)),
            ("loom.lock.luau", "return {}"),
            ("main.luau", main),
            ("Packages/Outer@v1/init.luau", "return 1"),
        ],
    );
}

#[test]
fn neocloud_json_is_carried_exactly_as_written_and_neoc_json_is_not() {
    let project = tempdir().unwrap();
    small(project.path(), "allow = {}", "print('x')\n");
    // bytes a re-serializing reader would change: CRLF, a trailing space, key order, a BOM-less non-ASCII name
    let signed: &[u8] = b"{\r\n  \"name\": \"skills\",\r\n  \"resource_allowlist\": [\"kv://skills/*\"] ,\r\n  \"exports\": [\"list\"],\r\n  \"apis\": [\"@neocloud/kv\"] \r\n}\r\n";
    fs::write(project.path().join("neocloud.json"), signed).unwrap();
    fs::write(
        project.path().join("neoc.json"),
        r#"{ "allow": ["@neoc/fs"] }"#,
    )
    .unwrap();
    let home = Home::new();
    let made = built(&home.neoc(project.path(), &["build", "--out", "dist"]));
    let archive =
        neoc_package::ntar::App::from_bytes(&fs::read(project.path().join(&made[0].0)).unwrap())
            .unwrap();
    assert_eq!(
        archive.files().get("neocloud.json").map(Vec::as_slice),
        Some(signed),
        "the exact original bytes"
    );
    assert_eq!(
        archive.label().files.get("neocloud.json"),
        Some(&sha256_hex(signed)),
        "and their hash"
    );
    assert!(
        !archive.files().contains_key("neoc.json"),
        "the request is the manifest's, not a neoc.json"
    );
    // changing a byte of it changes the app's digest
    fs::write(
        project.path().join("neocloud.json"),
        [signed, b" "].concat(),
    )
    .unwrap();
    let changed = built(&home.neoc(project.path(), &["build", "--out", "dist2"]));
    assert_ne!(changed[0].1, made[0].1);
}

#[test]
fn a_built_in_module_is_admitted_only_if_this_runtime_has_it_by_name() {
    let project = tempdir().unwrap();
    let home = Home::new();
    let here = Target::current().unwrap().as_str();
    let run = |main: &str| {
        small(project.path(), "allow = {}", main);
        let made = built(&home.neoc(
            project.path(),
            &["build", "--target", here, "--out", "dist"],
        ));
        let file = project.path().join(&made[0].0);
        let elsewhere = tempdir().unwrap();
        home.neoc(elsewhere.path(), &["run", file.to_str().unwrap()])
    };
    // Lute's embedded library, a folder's init, a deeper file
    assert_eq!(
        ok(&run(
            "local json = require('@std/json')\nlocal t = require('@std/test')\nprint(type(json), type(t))\n"
        )),
        "table\ttable\n"
    );
    for (module, provider) in [
        ("@std/nonesuch", "no runtime"),
        ("@lute/nonesuch", "no runtime"),
        ("@neoc/nonesuch", "no runtime"),
    ] {
        let message = refused(&run(&format!("print('{MARKER}')\nrequire('{module}')\n")));
        assert!(
            message.contains(&format!(
                "this app needs {module} (used by app), which {provider} provides"
            )),
            "{module}: {message}"
        );
    }
    // an explicit `init` is no module: the resolver does not offer the file `test/init.luau` by that name, `@std/test` is it
    let message = refused(&run(&format!(
        "print('{MARKER}')
require('@std/test/init')
"
    )));
    assert!(
        message.contains("this app needs @std/test/init (used by app), which no runtime provides"),
        "{message}"
    );
    // a platform module of `NeoCloud` is not denied to exist: this runtime only says it does not have it
    let message = refused(&run(&format!(
        "print('{MARKER}')
require('@neocloud/kv')
"
    )));
    assert!(
        message.contains("which this runtime does not provide: `@neocloud/*` modules"),
        "{message}"
    );
    assert!(
        !message.contains("no runtime provides") && !message.contains("only neocloud"),
        "{message}"
    );
}

#[test]
fn a_script_cannot_open_a_library_the_app_did_not_carry() {
    let project = tempdir().unwrap();
    let home = Home::new();
    // a library of the machine (this very binary: harmless to link, and not the app's), by an absolute path, a climb and
    // a relative path; allow-all is on, so only the loader's own rule is under test
    let main = format!(
        "for _, path in ipairs({{ [[{bin}]], './native/missing', '../../x.so' }}) do\n  local f, why = package.loadlib(path, '*')\n  print(tostring(f), why)\nend\n",
        bin = BIN.replace('\\', "/")
    );
    small(project.path(), "allow = {}", &main);
    let here = Target::current().unwrap().as_str();
    let made = built(&home.neoc(
        project.path(),
        &["build", "--target", here, "--out", "dist"],
    ));
    let file = project.path().join(&made[0].0);
    let elsewhere = tempdir().unwrap();
    let output = home.neoc(elsewhere.path(), &["run", "-A", file.to_str().unwrap()]);
    let printed = format!("{}{}", out(&output), err(&output));
    assert!(
        printed.contains("not a native library this app carries"),
        "{printed}"
    );
    assert!(!printed.contains("true"), "a library was linked: {printed}");
    assert!(
        !out(&output)
            .lines()
            .any(|line| line.starts_with("function") || line.starts_with("true")),
        "{printed}"
    );
}

#[test]
fn a_dependency_installed_under_its_own_name_is_found_when_the_alias_differs() {
    let project = tempdir().unwrap();
    put(
        project.path(),
        &[
            (
                "loom.config.luau",
                &format!(
                    "return {{ package = {{ name = 'demo', version = '1.0.0', dependencies = {{ shortname = {{ name = 'Outer', rev = 'v1', source = 'x', sourceKind = 'github' }} }} }}, neoc = {{ runtime = '{RELEASE}', entry = 'main.luau' }} }}"
                ),
            ),
            (
                ".luaurc",
                r#"{ "aliases": { "shortname": "./Packages/Outer@v1" } }"#,
            ),
            ("main.luau", "print(require('@shortname'))\n"),
            ("Packages/Outer@v1/init.luau", "return 'outer'"),
        ],
    );
    let home = Home::new();
    let made = built(&home.neoc(project.path(), &["build", "--out", "dist"]));
    let elsewhere = tempdir().unwrap();
    let file = project.path().join(&made[0].0);
    assert_eq!(
        ok(&home.neoc(elsewhere.path(), &["run", file.to_str().unwrap()])),
        "outer\n"
    );
    // and when it is not installed, the folder named is the package's own name, not the alias
    fs::remove_dir_all(project.path().join("Packages/Outer@v1")).unwrap();
    let output = home.neoc(project.path(), &["build", "--out", "dist3"]);
    assert!(!output.status.success());
    assert!(
        err(&output).contains("Packages/Outer@v1 is not installed"),
        "{}",
        err(&output)
    );
}

/// A native input given for one target is not a library for the others: each selected target is checked for every
/// native module the app needs, and a target without one is refused, writing nothing for any.
#[test]
fn a_native_given_only_for_linux_is_missing_for_the_other_targets_and_pure_windows_still_builds() {
    let home = Home::new();
    let project = tempdir().unwrap();
    put(
        project.path(),
        &[
            ("loom.config.luau", &manifest(ALL_TARGETS)),
            ("loom.lock.luau", "return {}"),
            (".luaurc", r#"{ "aliases": { "fast": "./native/fast" } }"#),
            ("main.luau", "print('x')\n"),
            ("Packages/Outer@v1/init.luau", "return 1"),
        ],
    );
    // not a real library: what is under test is which targets are given one
    let library = project.path().join("fast-linux.so");
    fs::write(&library, b"bytes standing in for the Linux library").unwrap();
    let native = format!("linux_x64:native/fast.so={}", library.display());
    let sum = format!(
        "linux_x64:native/fast.so={}",
        sha256_hex(b"bytes standing in for the Linux library")
    );
    let fails = |targets: &str, says: &[&str]| {
        let output = home.neoc(
            project.path(),
            &[
                "build", "--target", targets, "--native", &native, "--sha256", &sum, "--out",
                "dist",
            ],
        );
        assert!(
            !output.status.success(),
            "built for {targets}: {}",
            out(&output)
        );
        for line in says {
            assert!(
                err(&output).contains(line),
                "{targets}: wanted '{line}' in: {}",
                err(&output)
            );
        }
        assert!(
            !project.path().join("dist").exists(),
            "{targets}: a refused build writes nothing"
        );
    };
    // each of the other targets is refused by itself, naming the module and what it has
    fails(
        "macos_arm64",
        &["fast has no binary for macos_arm64 (it has: linux_x64)"],
    );
    fails(
        "linux_arm64",
        &["fast has no binary for linux_arm64 (it has: linux_x64)"],
    );
    fails(
        "windows_x64",
        &["fast: native modules are not supported on Windows (decision 009)"],
    );
    // asking for the lot is refused for the targets that lack it, and nothing is written for the one that has it
    fails(
        "linux_x64,macos_arm64,windows_x64",
        &[
            "fast has no binary for macos_arm64",
            "native modules are not supported on Windows",
        ],
    );
    // the app with no native module is not affected: it builds for Windows and macOS
    let pure = tempdir().unwrap();
    small(
        pure.path(),
        "targets = { \"macos_arm64\", \"windows_x64\" }",
        "print('pure')\n",
    );
    let made = built(&home.neoc(pure.path(), &["build", "--out", "dist"]));
    let names: Vec<_> = made
        .iter()
        .map(|(file, _)| file.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        [
            "demo-1.2.3-macos_arm64.app.ntar",
            "demo-1.2.3-windows_x64.app.ntar"
        ]
    );
}

/// A real native module of this workspace (the `neoc-module` test fixture), built once into a folder of its own; `None`
/// where apps carry no native library (Windows).
fn real_native_library() -> Option<PathBuf> {
    static BUILD: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if !Target::current()?.supports_native() {
        return None;
    }
    let _one_at_a_time = BUILD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let target = std::env::temp_dir().join("neoc-ntar-fixture-target");
    let status = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["build", "--target-dir"])
        .arg(&target)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../neoc-module/tests/fixture"))
        .status()
        .unwrap();
    assert!(status.success(), "building the native fixture");
    let extension = Target::current()?.library_extension();
    Some(
        target
            .join("debug")
            .join(format!("libhello_native.{extension}")),
    )
}

/// A library of this machine's format found in the project under another platform's suffix is not carried quietly (the
/// app would leave it out and an extensionless `require` would fail): the build refuses it and writes nothing, unless
/// a library with this target's suffix for the same module replaces it.
#[test]
#[allow(clippy::too_many_lines)] // one project, each way a library can arrive
fn a_real_library_under_the_wrong_suffix_is_refused_or_replaced_never_carried() {
    let Some(library) = real_native_library() else {
        return;
    };
    let here = Target::current().unwrap();
    let wrong = if here.library_extension() == "dll" {
        "so"
    } else {
        "dll"
    };
    let project = tempdir().unwrap();
    put(
        project.path(),
        &[
            ("loom.config.luau", &manifest("allow = {}")),
            ("loom.lock.luau", "return {}"),
            (".luaurc", r#"{ "aliases": { "fast": "./native/fast" } }"#),
            ("main.luau", "print('x')\n"),
            ("Packages/Outer@v1/init.luau", "return 1"),
        ],
    );
    let bytes = fs::read(&library).unwrap();
    assert!(
        bytes.starts_with(b"\x7fELF") || bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe]),
        "a real object file"
    );
    fs::create_dir_all(project.path().join("native")).unwrap();
    fs::write(project.path().join(format!("native/fast.{wrong}")), &bytes).unwrap();
    let home = Home::new();
    let target = here.as_str();
    let output = home.neoc(
        project.path(),
        &["build", "--target", target, "--out", "dist"],
    );
    assert!(!output.status.success(), "built: {}", out(&output));
    let ext = here.library_extension();
    assert!(
        err(&output).contains(&format!(
            "native/fast.{wrong}: a {target} library ends in .{ext}, not .{wrong}"
        )),
        "{}",
        err(&output)
    );
    assert!(
        !project.path().join("dist").exists(),
        "a refused build writes nothing"
    );
    // a valid library with this target's suffix, given for the module, replaces the mismatched copy, which is left out
    let given = project.path().join(format!("given.{ext}"));
    fs::write(&given, &bytes).unwrap();
    let native = format!("{target}:native/fast.{ext}={}", given.display());
    let sum = format!("{target}:native/fast.{ext}={}", sha256_hex(&bytes));
    let made = built(&home.neoc(
        project.path(),
        &[
            "build", "--target", target, "--native", &native, "--sha256", &sum, "--out", "dist",
        ],
    ));
    let archive =
        neoc_package::ntar::App::from_bytes(&fs::read(project.path().join(&made[0].0)).unwrap())
            .unwrap();
    assert!(archive.files().contains_key(&format!("native/fast.{ext}")));
    assert!(
        !archive
            .files()
            .contains_key(&format!("native/fast.{wrong}")),
        "the mismatched copy is not carried"
    );
    // the same library with the right suffix in the project builds as it did, and a pure app is untouched
    fs::remove_file(project.path().join(format!("native/fast.{wrong}"))).unwrap();
    // (the file given above sat in the project too; with no flag naming it, it would be a library of its own)
    fs::remove_file(&given).unwrap();
    fs::write(project.path().join(format!("native/fast.{ext}")), &bytes).unwrap();
    let again = built(&home.neoc(
        project.path(),
        &["build", "--target", target, "--out", "dist2"],
    ));
    assert_eq!(
        again[0].1, made[0].1,
        "the same app whether the library is in the project or given"
    );
    // an explicit source kept inside the project, under another name, plays only its role as the source: it is neither a
    // second dependency nor a file of the app
    fs::remove_file(project.path().join(format!("native/fast.{ext}"))).unwrap();
    fs::create_dir_all(project.path().join("vendor")).unwrap();
    let vendored = project.path().join(format!("vendor/fast-source.{wrong}"));
    fs::write(&vendored, &bytes).unwrap();
    let native = format!("{target}:native/fast.{ext}={}", vendored.display());
    let from_vendor = built(&home.neoc(
        project.path(),
        &[
            "build", "--target", target, "--native", &native, "--sha256", &sum, "--out", "dist3",
        ],
    ));
    assert_eq!(
        from_vendor[0].1, made[0].1,
        "the same app, whatever the source's name or place"
    );
    let archive = neoc_package::ntar::App::from_bytes(
        &fs::read(project.path().join(&from_vendor[0].0)).unwrap(),
    )
    .unwrap();
    assert!(
        archive
            .files()
            .keys()
            .all(|file| !file.starts_with("vendor/")),
        "the source is not carried"
    );
}

/// A `--native` source kept inside the project is not counted against the app's files: a large one for a target that is
/// not built here adds nothing to the app, and so cannot push the app over its size limit.
#[test]
fn an_explicit_source_inside_the_project_is_not_charged_to_the_apps_budget() {
    let Some(library) = real_native_library() else {
        return;
    };
    let here = Target::current().unwrap();
    let ext = here.library_extension();
    let project = tempdir().unwrap();
    put(
        project.path(),
        &[
            ("loom.config.luau", &manifest("allow = {}")),
            ("loom.lock.luau", "return {}"),
            (".luaurc", r#"{ "aliases": { "fast": "./native/fast" } }"#),
            (
                "main.luau",
                "print('x')
",
            ),
            ("Packages/Outer@v1/init.luau", "return 1"),
        ],
    );
    fs::create_dir_all(project.path().join("native")).unwrap();
    fs::copy(&library, project.path().join(format!("native/fast.{ext}"))).unwrap();
    // 4 MiB of assets and a source of nearly the whole budget: together over it, alone each within it
    let mib = 1024 * 1024;
    fs::write(project.path().join("assets.txt"), vec![b'a'; 4 * mib]).unwrap();
    fs::create_dir_all(project.path().join("vendor")).unwrap();
    let source = project.path().join("vendor/fast-other.so");
    fs::write(&source, vec![0u8; neoc_package::MAX_FILES - mib]).unwrap();
    let other = if here == Target::LinuxArm64 {
        "linux_x64"
    } else {
        "linux_arm64"
    };
    let native = format!("{other}:native/fast.so={}", source.display());
    let sum = format!("{other}:native/fast.so={}", "0".repeat(64));
    let home = Home::new();
    let made = built(&home.neoc(
        project.path(),
        &[
            "build",
            "--target",
            here.as_str(),
            "--native",
            &native,
            "--sha256",
            &sum,
            "--out",
            "dist",
        ],
    ));
    let archive =
        neoc_package::ntar::App::from_bytes(&fs::read(project.path().join(&made[0].0)).unwrap())
            .unwrap();
    assert!(archive.files().contains_key("assets.txt"));
    assert!(
        archive
            .files()
            .keys()
            .all(|file| !file.starts_with("vendor/"))
    );
    // without the flag the same file is an app file (or library) of its own, and the app is over its limit
    let output = home.neoc(
        project.path(),
        &["build", "--target", here.as_str(), "--out", "dist2"],
    );
    assert!(
        !output.status.success() && err(&output).contains("over its limits"),
        "{}",
        err(&output)
    );
}
