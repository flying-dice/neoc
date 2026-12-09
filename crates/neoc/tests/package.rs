//! `neoc bundle`, and `neoc run` of a directory, a `.zip` and a `.tar.gz`.

// clippy's allow-*-in-tests covers #[test] functions only; this file's helpers are test code too, where a failed
// step should fail the test
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::tempdir;

mod common;

const BIN: &str = env!("CARGO_BIN_EXE_neoc");

/// The files of a small app: its entry requires a module twice, and a library from `lib/` by its dotted name.
const APP: &[(&str, &str)] = &[
    ("neoc.json", r#"{ "allow": ["@neoc/json"] }"#),
    (
        "main.luau",
        "local json = require('@neoc/json')\nlocal a = require('counter')\nlocal b = require('counter')\n\
         print(a.next(), b.next(), require('lib.greet').hello('world'), json.object() ~= nil)",
    ),
    (
        "counter.luau",
        "print('counter loaded')\nlocal n = 0\nreturn { next = function() n += 1 return n end }",
    ),
    (
        "lib/greet.luau",
        "return { hello = function(name) return 'hello ' .. name end }",
    ),
];

fn write_app(dir: &Path) {
    for (path, body) in APP {
        let file = dir.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, body).unwrap();
    }
}

/// `neoc <args>` in `cwd`; a `run` never asks, whatever is attached to the test's terminal.
fn neoc(cwd: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(BIN);
    command.current_dir(cwd);
    match args.split_first() {
        // neoc's flags go before the script: every argument after it is the script's
        Some((&"run", rest)) => command.args(["run", "--no-prompt"]).args(rest),
        _ => command.args(args),
    };
    command.output().unwrap()
}

fn stdout(out: &Output) -> String {
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // Windows ends a printed line with `\r\n`
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn tar_gz(under: &str) -> Vec<u8> {
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (path, body) in APP {
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, format!("{under}{path}"), body.as_bytes())
            .unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

fn zip() -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (path, body) in APP {
        writer.start_file(*path, options).unwrap();
        writer.write_all(body.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

const EXPECTED: &str = "counter loaded\n1\t2\thello world\ttrue\n";

#[test]
fn a_bundle_runs_as_a_script_and_each_module_runs_once() {
    let dir = tempdir().unwrap();
    write_app(dir.path());
    let built = stdout(&neoc(
        dir.path(),
        &["bundle", "main.luau", "-o", "app.luau"],
    ));
    assert!(built.contains("built app.luau"), "{built}");
    let text = fs::read_to_string(dir.path().join("app.luau")).unwrap();
    // the header carries what neoc.json allows, and the files the entry requires are inside
    assert!(
        text.starts_with("--[[neoc-bundle 1\n") && text.contains("\"@neoc/json\""),
        "{text}"
    );
    assert!(
        text.contains("neoc-chunk counter.luau]]") && text.contains("neoc-chunk lib/greet.luau]]"),
        "{text}"
    );
    // run from an empty directory, with the sources gone: the bundle is all it needs
    let elsewhere = tempdir().unwrap();
    fs::copy(
        dir.path().join("app.luau"),
        elsewhere.path().join("app.luau"),
    )
    .unwrap();
    assert_eq!(
        stdout(&neoc(
            elsewhere.path(),
            &["run", "--allow", "@neoc/json", "app.luau"]
        )),
        EXPECTED
    );
}

#[test]
fn a_bundle_warns_of_a_require_with_a_computed_name_naming_the_file_and_line() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("main.luau"),
        "local a = require('a')\nlocal kind = 'x'\nreturn require('mod_' .. kind)",
    )
    .unwrap();
    fs::write(dir.path().join("a.luau"), "return 1").unwrap();
    let out = neoc(dir.path(), &["bundle", "main.luau", "-o", "app.luau"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && String::from_utf8_lossy(&out.stdout).contains("built app.luau"),
        "{stderr}"
    );
    for expected in [
        "warning: main.luau:3:",
        "computed name",
        "can't be included",
        "looked up at run time",
    ] {
        assert!(stderr.contains(expected), "{expected} in {stderr}");
    }
    assert!(
        !stderr.contains("a.luau"),
        "a literal require is not a warning: {stderr}"
    );
}

#[test]
fn a_directory_a_zip_and_a_tar_gz_run_the_same_entry() {
    let dir = tempdir().unwrap();
    write_app(dir.path());
    let elsewhere = tempdir().unwrap();
    fs::write(elsewhere.path().join("app.zip"), zip()).unwrap();
    fs::write(elsewhere.path().join("flat.tar.gz"), tar_gz("")).unwrap();
    fs::write(elsewhere.path().join("nested.tgz"), tar_gz("app/")).unwrap();
    let dir_path = dir.path().to_string_lossy().into_owned();
    for target in [dir_path.as_str(), "app.zip", "flat.tar.gz", "nested.tgz"] {
        // the package asks for @neoc/json; with nobody to ask, the flag is the answer
        assert_eq!(
            stdout(&neoc(
                elsewhere.path(),
                &["run", "--allow", "@neoc/json", target]
            )),
            EXPECTED,
            "{target}"
        );
    }
}

/// A `.zip` of `files`.
fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, body) in files {
        writer
            .start_file(*path, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(body.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

const REQUESTING: &[(&str, &str)] = &[
    ("neoc.json", r#"{ "allow": ["@neoc/json", "@neoc/time"] }"#),
    ("main.luau", "print(require('@neoc/json').object() ~= nil)"),
];

/// A package's `allow` is a request: with nobody to ask, the run is refused up front with the list and the fix, and
/// nothing is granted by the file alone.
#[test]
fn a_package_that_asks_for_modules_is_refused_without_a_terminal_with_the_list_and_the_fix() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("app.zip"), zip_of(REQUESTING)).unwrap();
    let out = neoc(dir.path(), &["run", "app.zip"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success() && out.stdout.is_empty());
    for expected in [
        "app.zip",
        "@neoc/json, @neoc/time",
        "nobody to ask",
        "--allow @neoc/json,@neoc/time",
        "at a terminal",
    ] {
        assert!(stderr.contains(expected), "{expected} in {stderr}");
    }
    // a flag for some of them leaves the rest to ask about; -A grants all
    let partly = neoc(dir.path(), &["run", "--allow", "@neoc/json", "app.zip"]);
    assert!(
        String::from_utf8_lossy(&partly.stderr).contains("--allow @neoc/time"),
        "{}",
        String::from_utf8_lossy(&partly.stderr)
    );
    assert_eq!(
        stdout(&neoc(dir.path(), &["run", "-A", "app.zip"])),
        "true\n"
    );
}

/// At a terminal one prompt lists every module the package asks for. "Once" grants for the run and records nothing;
/// "always" is kept in the trust store under the archive's hash, so the same archive is not asked again and a changed
/// one is.
#[test]
fn a_package_request_is_confirmed_once_at_a_terminal_and_always_is_kept_per_archive() {
    let dir = tempdir().unwrap();
    let config = tempdir().unwrap();
    let env = [("XDG_CONFIG_HOME", config.path().to_str().unwrap())];
    fs::write(dir.path().join("app.zip"), zip_of(REQUESTING)).unwrap();
    // `script` is not on every machine
    let Some(shown) = common::answer_prompt(dir.path(), &["run", "app.zip"], &env, "o") else {
        return;
    };
    assert!(
        shown.contains("app.zip asks to load these modules")
            && shown.contains("    @neoc/json")
            && shown.contains("    @neoc/time"),
        "{shown}"
    );
    assert!(shown.contains("true"), "{shown}");
    assert!(
        !config.path().join("neoc/trust").exists(),
        "once records nothing"
    );

    let shown = common::answer_prompt(dir.path(), &["run", "app.zip"], &env, "a").unwrap();
    assert!(
        shown.contains("true") && shown.contains("neoc/trust/"),
        "{shown}"
    );
    let again = Command::new(BIN)
        .args(["run", "--no-prompt", "app.zip"])
        .envs(env)
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&again), "true\n");

    // a changed archive is a different key: asked about again, and refused where no one can answer
    let changed: Vec<_> = REQUESTING
        .iter()
        .map(|(path, body)| {
            #[allow(clippy::case_sensitive_file_extension_comparisons)]
            // REQUESTING's names are lower case
            let luau = path.ends_with(".luau");
            (
                *path,
                if luau {
                    format!("{body}\n-- changed")
                } else {
                    (*body).to_owned()
                },
            )
        })
        .collect();
    let changed: Vec<_> = changed
        .iter()
        .map(|(path, body)| (*path, body.as_str()))
        .collect();
    fs::write(dir.path().join("app.zip"), zip_of(&changed)).unwrap();
    let refused = Command::new(BIN)
        .args(["run", "--no-prompt", "app.zip"])
        .envs(env)
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(
        !refused.status.success()
            && String::from_utf8_lossy(&refused.stderr).contains("nobody to ask")
    );
}

/// A directory asks the same way; its answer is kept in the trust store and its own `neoc.json` is left as it was.
#[test]
fn a_directory_package_request_is_confirmed_and_kept_in_the_trust_store() {
    let dir = tempdir().unwrap();
    let config = tempdir().unwrap();
    let env = [("XDG_CONFIG_HOME", config.path().to_str().unwrap())];
    fs::create_dir(dir.path().join("pkg")).unwrap();
    for (path, body) in REQUESTING {
        fs::write(dir.path().join("pkg").join(path), body).unwrap();
    }
    let Some(shown) = common::answer_prompt(dir.path(), &["run", "pkg"], &env, "a") else {
        return;
    };
    assert!(
        shown.contains("pkg asks to load these modules") && shown.contains("true"),
        "{shown}"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("pkg/neoc.json")).unwrap(),
        REQUESTING[0].1
    );
    assert_eq!(
        fs::read_dir(config.path().join("neoc/trust"))
            .unwrap()
            .count(),
        1
    );
    let again = Command::new(BIN)
        .args(["run", "--no-prompt", "pkg"])
        .envs(env)
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&again), "true\n");
}

#[test]
fn a_package_loads_only_what_its_neoc_json_allows() {
    let elsewhere = tempdir().unwrap();
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, body) in [
        ("neoc.json", r#"{ "allow": [] }"#),
        ("main.luau", "require('@neoc/json')"),
    ] {
        writer
            .start_file(path, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(body.as_bytes()).unwrap();
    }
    fs::write(
        elsewhere.path().join("app.zip"),
        writer.finish().unwrap().into_inner(),
    )
    .unwrap();
    let out = neoc(elsewhere.path(), &["run", "app.zip"]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("@neoc/json"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // and the flag grants it, as it does for a script
    assert!(
        neoc(
            elsewhere.path(),
            &["run", "--allow", "@neoc/json", "app.zip"]
        )
        .status
        .success()
    );
}

#[test]
fn a_package_without_its_entry_says_so() {
    let elsewhere = tempdir().unwrap();
    fs::create_dir(elsewhere.path().join("empty")).unwrap();
    fs::write(elsewhere.path().join("empty/neoc.json"), "{}").unwrap();
    let out = neoc(elsewhere.path(), &["run", "empty"]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("there is no main.luau"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// "Allow always" for a directory package writes that package's own `neoc.json`, not one in the working directory; for an
/// archive, which cannot be changed, it writes the trust store under the archive's hash, and a later run is not asked.
#[test]
fn allow_always_for_a_package_goes_to_its_own_neoc_json_or_the_trust_store() {
    let dir = tempdir().unwrap();
    fs::create_dir(dir.path().join("pkg")).unwrap();
    fs::write(
        dir.path().join("pkg/main.luau"),
        "print(require('@neoc/json').object() ~= nil)",
    )
    .unwrap();
    let config = tempdir().unwrap();
    let env = [("XDG_CONFIG_HOME", config.path().to_str().unwrap())];
    // `script` is not on every machine
    let Some(shown) = common::answer_prompt(dir.path(), &["run", "pkg"], &env, "a") else {
        return;
    };
    assert!(
        shown.contains("neoc wants to load @neoc/json") && shown.contains("pkg/neoc.json"),
        "{shown}"
    );
    assert!(
        fs::read_to_string(dir.path().join("pkg/neoc.json"))
            .unwrap()
            .contains("@neoc/json")
    );
    assert!(
        !dir.path().join("neoc.json").exists(),
        "the working directory is not the package's"
    );
    // what the folder's `neoc.json` now requests is recorded as accepted, so the next run does not ask about it again
    let trust = config.path().join("neoc/trust");
    let accepted: Vec<_> = fs::read_dir(&trust)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(accepted.len(), 1, "one file, named for the folder's path");
    assert!(
        fs::read_to_string(&accepted[0])
            .unwrap()
            .contains("@neoc/json")
    );
    let again = Command::new(BIN)
        .args(["run", "--no-prompt", "pkg"])
        .envs(env)
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(
        stdout(&again),
        "true\n",
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );

    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, body) in [
        ("neoc.json", "{}"),
        ("main.luau", "print(require('@neoc/json').object() ~= nil)"),
    ] {
        writer
            .start_file(path, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(body.as_bytes()).unwrap();
    }
    fs::write(
        dir.path().join("app.zip"),
        writer.finish().unwrap().into_inner(),
    )
    .unwrap();
    let archive = ["run", "app.zip"];
    common::answer_prompt(dir.path(), &archive, &env, "a").unwrap();
    assert!(!dir.path().join("neoc.json").exists());
    let trusted: Vec<_> = fs::read_dir(&trust)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(
        trusted.len(),
        2,
        "the folder's file, and one named for the archive's hash"
    );
    let file = trusted
        .into_iter()
        .find(|path| *path != accepted[0])
        .unwrap();
    assert!(
        file.extension().is_some_and(|e| e == "json")
            && fs::read_to_string(&file).unwrap().contains("@neoc/json")
    );
    // the same archive is not asked again
    let again = Command::new(BIN)
        .args(["run", "--no-prompt", "app.zip"])
        .envs(env)
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&again), "true\n");
}

/// `neoc compile` carries a built-in grant (`@neoc/time`, `@lute/system`) as it is, and looks for a native library only
/// for a bare name: a scoped one is never taken for a library to bundle.
#[test]
fn a_compiled_executable_carries_scoped_grants_without_looking_for_a_library() {
    let dir = tempdir().unwrap();
    let app_dir = dir.path().join("timed");
    fs::create_dir(&app_dir).unwrap();
    fs::write(
        app_dir.join("neoc.json"),
        r#"{ "allow": ["@neoc/time", "@lute/system"] }"#,
    )
    .unwrap();
    fs::write(
        app_dir.join("main.luau"),
        "print(type(require('@neoc/time')), type(require('@lute/system')))",
    )
    .unwrap();
    let built = neoc(dir.path(), &["compile", "timed"]);
    assert!(
        built.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(app_dir.join("timed"))
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&run.stdout).replace("\r\n", "\n"),
        "table\ttable\n",
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// `neoc compile` refuses a former built-in name in `neoc.json` as `neoc run` does (E0005, with the new name), and never
/// looks for it as a native library that is "not built".
#[test]
fn compile_refuses_a_former_built_in_name_with_its_new_name() {
    let dir = tempdir().unwrap();
    let app_dir = dir.path().join("old");
    fs::create_dir(&app_dir).unwrap();
    fs::write(app_dir.join("neoc.json"), r#"{ "allow": ["lib:json"] }"#).unwrap();
    fs::write(
        app_dir.join("main.luau"),
        "print(require('@neoc/json') ~= nil)",
    )
    .unwrap();
    let built = neoc(dir.path(), &["compile", "old"]);
    let stderr = String::from_utf8_lossy(&built.stderr);
    assert_eq!(built.status.code(), Some(1), "stderr: {stderr}");
    assert!(stderr.contains("neoc::E0005"), "stderr: {stderr}");
    assert!(
        stderr.contains("lib:json is now @neoc/json"),
        "stderr: {stderr}"
    );
    assert!(!stderr.contains("not built"), "stderr: {stderr}");
    assert!(!app_dir.join("old").exists());
}

/// A compiled executable runs each bundled file as a chunk named for it, so an error says `main.luau:<line>` as
/// `neoc run` does, for the entry and for a module it requires.
#[test]
fn a_compiled_executable_names_the_script_and_line_of_a_refusal_and_an_error() {
    let dir = tempdir().unwrap();
    let compile_and_run = |app: &str, files: &[(&str, &str)]| {
        let app_dir = dir.path().join(app);
        fs::create_dir(&app_dir).unwrap();
        for (path, body) in files {
            fs::write(app_dir.join(path), body).unwrap();
        }
        let built = neoc(dir.path(), &["compile", app]);
        assert!(
            built.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&built.stderr)
        );
        let run = Command::new(app_dir.join(app))
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(!run.status.success());
        String::from_utf8_lossy(&run.stderr).into_owned()
    };

    let refusal = compile_and_run(
        "refusing",
        &[
            ("neoc.json", r#"{ "allow": [] }"#),
            ("main.luau", "local x = 1\nlocal fs = require('@neoc/fs')"),
        ],
    );
    assert!(refusal.contains("main.luau:2"), "{refusal}");
    assert!(!refusal.contains("host.rs"), "{refusal}");

    let failure = compile_and_run(
        "failing",
        &[
            ("main.luau", "print('start')\nrequire('boom')"),
            ("boom.luau", "local y = 1\nerror('boom')"),
        ],
    );
    assert!(
        failure.contains("boom.luau:2: boom") && failure.contains("\nmain.luau:2\n"),
        "{failure}"
    );
}

/// What a script tries, one line each: `reached <value>` when a file outside the package was loaded, else the first
/// line of the error. `FOLDER` stands for the folder that holds `outside.luau`, written with `/`.
const ATTEMPTS: &str = r#"
for _, attempt in {
    function() return require("../outside") end,
    function() return require("@outside/outside") end,
    function() return require("FOLDER/outside") end,
    function() package.path = "FOLDER/?.luau" return require("outside") end,
} do
    local ok, result = pcall(attempt)
    print(if ok then "reached " .. tostring(result) else (string.split(tostring(result), "\n")[1]))
end
"#;

/// A package, whether a folder or an archive, reads only its own files (decision 014): `outside.luau`, which is on
/// disk beside it and which a loose script in the same folder reaches by `..` and by an alias, is not found from inside
/// the package by `..` past its root, by an absolute alias (a package carries no hidden files, so no `.luaurc`), by an
/// absolute name, or by an absolute `package.path`.
#[test]
fn a_package_reaches_no_file_outside_it_by_a_climb_an_absolute_alias_a_name_or_a_path() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("outside.luau"), "return 'outside'").unwrap();
    let folder = dir.path().to_string_lossy().replace('\\', "/");
    let main = ATTEMPTS.replace("FOLDER", &folder);
    let config = format!(r#"{{"aliases": {{"outside": "{folder}"}}}}"#);
    let files = [
        ("neoc.json", "{}"),
        ("main.luau", main.as_str()),
        (".luaurc", config.as_str()),
    ];
    fs::create_dir(dir.path().join("app")).unwrap();
    for (path, body) in files {
        fs::write(dir.path().join("app").join(path), body).unwrap();
    }
    fs::write(dir.path().join("app.zip"), zip_of(&files)).unwrap();

    // a loose script reaches the file by the climb and the alias: it is there
    let loose = stdout(&neoc(dir.path(), &["run", "app/main.luau"]));
    let lines: Vec<&str> = loose.lines().collect();
    assert_eq!(
        lines[..2],
        ["reached outside", "reached outside"],
        "{loose}"
    );

    for package in ["app", "app.zip"] {
        let out = stdout(&neoc(dir.path(), &["run", package]));
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 4, "{package}: {out}");
        assert!(
            lines[0].contains("could not get parent"),
            "{package}: {out}"
        );
        assert!(
            lines[1].contains("@outside is not a valid alias"),
            "{package}: {out}"
        );
        assert!(lines[2].contains("not found"), "{package}: {out}");
        assert!(
            lines[3].contains("module 'outside' not found"),
            "{package}: {out}"
        );
    }
}

/// A compiled executable takes the Luau files it carries from itself, and looks for any other from the working
/// directory, as a script does (design 005): a carried module is the bundled copy even beside a different file of its
/// name, and a module it does not carry is the one on disk.
#[test]
fn a_compiled_executable_takes_carried_files_from_itself_and_others_from_the_working_directory() {
    let dir = tempdir().unwrap();
    let app = dir.path().join("app");
    fs::create_dir(&app).unwrap();
    // the second name is computed, so the bundle cannot follow it and the executable does not carry that file
    fs::write(
        app.join("main.luau"),
        "local name = 'not' .. '_carried'\nprint(require('carried'), require(name))",
    )
    .unwrap();
    fs::write(app.join("carried.luau"), "return 'bundled'").unwrap();
    let built = neoc(dir.path(), &["compile", "app"]);
    assert!(
        built.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let elsewhere = tempdir().unwrap();
    for (path, body) in [
        ("carried.luau", "return 'from the disk'"),
        ("not_carried.luau", "return 'from the working directory'"),
    ] {
        fs::write(elsewhere.path().join(path), body).unwrap();
    }
    let run = Command::new(app.join("app"))
        .current_dir(elsewhere.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&run), "bundled\tfrom the working directory\n");
}

/// Story 014 and 015, relative requires: a two-file app whose entry requires `./adder` returns 42 as source, as one
/// bundle file and as a compiled executable, each run from a directory that holds none of the app's files. `lib/` adds a
/// second level, so a file reached by a relative path that itself requires another relative path (`../util`) is found
/// from its own folder, not the entry's.
const RELATIVE_APP: &[(&str, &str)] = &[
    (
        "main.luau",
        "local adder = require('./adder')\nlocal nested = require('./lib/nested')\nprint(adder.add(40, 2), nested.value)",
    ),
    (
        "adder.luau",
        "return { add = function(a, b) return a + b end }",
    ),
    (
        "lib/nested.luau",
        "return { value = require('../util').value }",
    ),
    ("util.luau", "return { value = 'util' }"),
];

fn write_relative_app(dir: &Path) {
    for (path, body) in RELATIVE_APP {
        let file = dir.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, body).unwrap();
    }
}

const RELATIVE_EXPECTED: &str = "42\tutil\n";

/// The control: the app's source, run by its path from a directory of its own.
#[test]
fn a_relative_require_runs_from_source_in_any_working_directory() {
    let dir = tempdir().unwrap();
    write_relative_app(dir.path());
    assert_eq!(
        stdout(&neoc(dir.path(), &["run", "main.luau"])),
        RELATIVE_EXPECTED
    );
    let elsewhere = tempdir().unwrap();
    let entry = dir.path().join("main.luau");
    assert_eq!(
        stdout(&neoc(elsewhere.path(), &["run", entry.to_str().unwrap()])),
        RELATIVE_EXPECTED
    );
}

#[test]
fn a_bundle_of_relative_requires_runs_from_a_separate_directory() {
    let dir = tempdir().unwrap();
    write_relative_app(dir.path());
    let built = stdout(&neoc(
        dir.path(),
        &["bundle", "main.luau", "-o", "app.luau"],
    ));
    assert!(built.contains("built app.luau"), "{built}");
    let elsewhere = tempdir().unwrap();
    fs::copy(
        dir.path().join("app.luau"),
        elsewhere.path().join("app.luau"),
    )
    .unwrap();
    assert_eq!(
        stdout(&neoc(elsewhere.path(), &["run", "app.luau"])),
        RELATIVE_EXPECTED
    );
    // and by its path, from a directory that holds neither the app's files nor the bundle
    let neither = tempdir().unwrap();
    let bundle = elsewhere.path().join("app.luau");
    assert_eq!(
        stdout(&neoc(neither.path(), &["run", bundle.to_str().unwrap()])),
        RELATIVE_EXPECTED
    );
}

#[test]
fn a_compiled_executable_of_relative_requires_runs_from_a_separate_directory() {
    let dir = tempdir().unwrap();
    write_relative_app(dir.path());
    let built = neoc(dir.path(), &["compile", ".", "-o", "app.exe"]);
    assert!(
        built.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let elsewhere = tempdir().unwrap();
    let run = Command::new(dir.path().join("app.exe"))
        .current_dir(elsewhere.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&run), RELATIVE_EXPECTED);
    // with the app's sources gone, the executable is all there is
    fs::remove_dir_all(dir.path().join("lib")).unwrap();
    fs::remove_file(dir.path().join("adder.luau")).unwrap();
    fs::remove_file(dir.path().join("util.luau")).unwrap();
    let again = Command::new(dir.path().join("app.exe"))
        .current_dir(elsewhere.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&again), RELATIVE_EXPECTED);
}

/// What `neoc run <entry>` does in the app's folder, and what the bundle of the same app does from a directory of its
/// own, with the sources gone: the same stdout when the source succeeds, and a refusal when the source is refused.
/// Compiled likewise.
fn same_as_source(what: &str, entry: &str, files: &[(&str, &str)]) -> (bool, String) {
    let dir = tempdir().unwrap();
    for (path, body) in files {
        let file = dir.path().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, body).unwrap();
    }
    let source = neoc(dir.path(), &["run", entry]);
    let expected = (
        source.status.success(),
        String::from_utf8_lossy(&source.stdout).replace("\r\n", "\n"),
    );
    let built = neoc(dir.path(), &["bundle", entry, "-o", "out.luau"]);
    assert!(
        built.status.success(),
        "{what}: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let exe = neoc(
        dir.path(),
        &["compile", ".", "--entry", entry, "-o", "out.exe"],
    );
    assert!(
        exe.status.success(),
        "{what}: {}",
        String::from_utf8_lossy(&exe.stderr)
    );
    let elsewhere = tempdir().unwrap();
    fs::copy(
        dir.path().join("out.luau"),
        elsewhere.path().join("out.luau"),
    )
    .unwrap();
    fs::copy(dir.path().join("out.exe"), elsewhere.path().join("out.exe")).unwrap();
    // the app's own files are gone from where it is run, and from where it was built
    for (path, _) in files {
        let _ = fs::remove_file(dir.path().join(path));
    }
    let bundled = neoc(elsewhere.path(), &["run", "out.luau"]);
    let compiled = Command::new(elsewhere.path().join("out.exe"))
        .current_dir(elsewhere.path())
        .output()
        .unwrap();
    for (how, got) in [("bundle", &bundled), ("compiled", &compiled)] {
        assert_eq!(
            got.status.success(),
            expected.0,
            "{what}, {how}: source {}, stdout {:?}, stderr {}",
            expected.0,
            String::from_utf8_lossy(&got.stdout),
            String::from_utf8_lossy(&got.stderr)
        );
        if expected.0 {
            assert_eq!(
                String::from_utf8_lossy(&got.stdout).replace("\r\n", "\n"),
                expected.1,
                "{what}, {how}"
            );
        }
    }
    expected
}

/// A case of the parity check: what it shows, the entry, and the app's files.
type Case<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

/// A bundle and a compiled executable resolve a relative path as the source does: what the engine refuses, they refuse
/// (two candidate files, two `init` files, a file called `init`, an `init` file at the root, a folder stepped through
/// that is not there, a cycle), and what it finds they find, with the arguments the module is given and once however
/// the file is named (a relative path, a local alias).
#[test]
fn a_bundle_and_an_executable_resolve_relative_paths_as_the_source_does() {
    let refused: &[Case] = &[
        (
            "both extensions",
            "main.luau",
            &[
                ("main.luau", "print(require('./x'))"),
                ("x.luau", "return 1"),
                ("x.lua", "return 2"),
            ],
        ),
        (
            "both init files",
            "main.luau",
            &[
                ("main.luau", "print(require('./x'))"),
                ("x/init.luau", "return 1"),
                ("x/init.lua", "return 2"),
            ],
        ),
        (
            "an explicit init",
            "main.luau",
            &[
                ("main.luau", "print(require('./pkg/init'))"),
                ("pkg/init.luau", "return 1"),
            ],
        ),
        (
            "an init file at the root",
            "init.luau",
            &[
                ("init.luau", "print(require('./x'))"),
                ("x.luau", "return 1"),
            ],
        ),
        (
            "a missing folder stepped through",
            "main.luau",
            &[
                ("main.luau", "print(require('./missing/../x'))"),
                ("x.luau", "return 1"),
            ],
        ),
        (
            "a cycle",
            "main.luau",
            &[
                ("main.luau", "print(require('./a'))"),
                ("a.luau", "return require('./b')"),
                ("b.luau", "return require('./a')"),
            ],
        ),
    ];
    for (what, entry, files) in refused {
        let (succeeded, _) = same_as_source(what, entry, files);
        assert!(!succeeded, "{what}: the source refuses it");
    }
    let (succeeded, stdout) = same_as_source(
        "arguments",
        "main.luau",
        &[
            ("main.luau", "print(require('./count'))"),
            ("count.luau", "return select('#', ...)"),
        ],
    );
    assert!(succeeded && stdout == "0\n", "{stdout}");
    let (succeeded, stdout) = same_as_source(
        "one module by a path and by an alias",
        "main.luau",
        &[
            (".luaurc", r#"{ "aliases": { "lib": "./lib" } }"#),
            (
                "main.luau",
                "local a = require('./lib/shared')\nlocal b = require('@lib/shared')\nprint(a == b)",
            ),
            ("lib/shared.luau", "return {}"),
        ],
    );
    assert!(succeeded && stdout == "true\n", "{stdout}");
}

/// Where the engine reads an alias from, what it refuses in a configuration, and how it reads a path, the bundle and the
/// executable follow: an `init` file takes its aliases from its parent folder's configuration, the nearest definition
/// wins, a `.luaurc` with a key the engine refuses defines nothing, and `.` and an empty component of a path are
/// skipped.
#[test]
fn a_bundle_and_an_executable_read_aliases_and_paths_as_the_engine_does() {
    let (succeeded, stdout) = same_as_source(
        "an init file's aliases",
        "main.luau",
        &[
            ("main.luau", "print(require('./pkg'))"),
            (".luaurc", r#"{ "aliases": { "sub": "./wrong" } }"#),
            ("pkg/.luaurc", r#"{ "aliases": { "sub": "./deeper" } }"#),
            ("pkg/init.luau", "return require('@sub/x')"),
            ("pkg/deeper/x.luau", "return 'pkg'"),
            ("wrong/x.luau", "return 'root'"),
        ],
    );
    assert!(succeeded && stdout == "root\n", "{stdout}");
    let (succeeded, stdout) = same_as_source(
        "the nearest alias",
        "main.luau",
        &[
            (
                "main.luau",
                "print(require('@sub/x'), require('./nested/inner'))",
            ),
            (".luaurc", r#"{ "aliases": { "sub": "./wrong" } }"#),
            ("nested/.luaurc", r#"{ "aliases": { "sub": "./deeper" } }"#),
            ("nested/inner.luau", "return require('@sub/x')"),
            ("nested/deeper/x.luau", "return 'nested'"),
            ("wrong/x.luau", "return 'root'"),
        ],
    );
    assert!(succeeded && stdout == "root\tnested\n", "{stdout}");
    let (succeeded, _) = same_as_source(
        "an unknown key in .luaurc",
        "main.luau",
        &[
            ("main.luau", "print(require('@sub/x'))"),
            (
                ".luaurc",
                r#"{ "aliases": { "sub": "./wrong" }, "bogus": 1 }"#,
            ),
            ("wrong/x.luau", "return 'root'"),
        ],
    );
    assert!(!succeeded);
    let (succeeded, stdout) = same_as_source(
        "dots and empty components",
        "main.luau",
        &[
            (
                "main.luau",
                "print(require('./sub/./x'), require('./sub//x'))",
            ),
            ("sub/x.luau", "return 'x'"),
        ],
    );
    assert!(succeeded && stdout == "x\tx\n", "{stdout}");
    // a module that returns `false` is cached as `false`: it runs once however often it is required, and by whichever
    // spelling
    let (succeeded, stdout) = same_as_source(
        "a module that returns false",
        "main.luau",
        &[
            (
                "main.luau",
                "print(require('./off'), require('./off'), require('.//off'))",
            ),
            ("off.luau", "print('ran')\nreturn false"),
        ],
    );
    assert!(
        succeeded && stdout == "ran\nfalse\tfalse\tfalse\n",
        "{stdout}"
    );
}

/// A package entry written the way the platform writes a path (`sub\main.luau` on Windows) bundles and compiles its
/// relative requires as the slash spelling does.
#[cfg(windows)]
#[test]
fn a_bundle_and_an_executable_of_a_backslash_entry_include_its_relative_requires() {
    let (succeeded, stdout) = same_as_source(
        "a backslash entry",
        "sub\\main.luau",
        &[
            ("sub/main.luau", "print(require('./helper'))"),
            ("sub/helper.luau", "return 'helper'"),
        ],
    );
    assert!(succeeded && stdout == "helper\n", "{stdout}");
}

/// A folder `LUA_PATH` names beside the app is searched for a bare name, as `neoc run` searches it, so the bundle holds that
/// file and runs where neither the app's files nor `LUA_PATH` are (story 014, criterion 1; the greeter example).
#[test]
fn a_bundle_holds_a_library_found_through_lua_path_beside_the_app() {
    let dir = tempdir().unwrap();
    let app = dir.path().join("app");
    fs::create_dir_all(&app).unwrap();
    fs::create_dir_all(dir.path().join("lib")).unwrap();
    fs::write(app.join("main.luau"), "print(require('shared_lib').value)").unwrap();
    fs::write(
        dir.path().join("lib/shared_lib.luau"),
        "return { value = 'beside' }",
    )
    .unwrap();
    let built = Command::new(BIN)
        .current_dir(&app)
        .env("LUA_PATH", "../lib/?.luau;;")
        .args(["bundle", "main.luau", "-o", "app.luau"])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let text = fs::read_to_string(app.join("app.luau")).unwrap();
    assert!(text.contains("return { value = 'beside' }"), "{text}");
    let elsewhere = tempdir().unwrap();
    let bundle = app.join("app.luau");
    let run = Command::new(BIN)
        .current_dir(elsewhere.path())
        .env_remove("LUA_PATH")
        .args(["run", "--no-prompt", bundle.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(
        stdout(&run),
        "beside
"
    );
}

/// A link inside the app's folder is followed, as it is for `neoc run`; one that leads out of the folder is not, and
/// what it leads to is not read for the bundle.
#[cfg(unix)]
#[test]
fn a_bundle_follows_a_link_inside_the_app_and_not_one_that_leads_out() {
    use std::os::unix::fs::symlink;
    let dir = tempdir().unwrap();
    let app = dir.path().join("app");
    fs::create_dir_all(app.join("real")).unwrap();
    fs::create_dir_all(dir.path().join("outside")).unwrap();
    fs::write(app.join("real/inside.luau"), "return 'inside'").unwrap();
    fs::write(dir.path().join("outside/escaped.luau"), "return 'escaped'").unwrap();
    symlink(app.join("real"), app.join("linked")).unwrap();
    symlink(dir.path().join("outside"), app.join("out")).unwrap();
    fs::write(
        app.join("main.luau"),
        "print(require('./linked/inside'))
print(pcall(require, './out/escaped'))",
    )
    .unwrap();
    let built = neoc(&app, &["bundle", "main.luau", "-o", "app.luau"]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let text = fs::read_to_string(app.join("app.luau")).unwrap();
    assert!(
        text.contains("neoc-chunk real/inside.luau]]")
            || text.contains("neoc-chunk linked/inside.luau]]"),
        "{text}"
    );
    assert!(!text.contains("return 'escaped'"), "{text}");
}

/// Under `neoc run` a module found by path has global variables of its own: what it assigns reaches neither the script nor
/// another module. A bundle runs its modules as closures of one script, which share that script's globals, and no
/// script can give a closure another table (`setfenv`, `load` and `getfenv` are not offered, and `_G` is read-only), so
/// this needs the host to run each bundled module on its own table: it is a known gap (design 005), kept here as the
/// acceptance check to turn on with it.
#[test]
#[ignore = "bundled modules share the script's globals until the host runs each on a table of its own (design 005)"]
fn a_bundle_gives_each_module_global_variables_of_its_own() {
    let (succeeded, stdout) = same_as_source(
        "global variables of a module",
        "main.luau",
        &[
            (
                "main.luau",
                "mine = 5
print(require('./a'), shared, mine)",
            ),
            (
                "a.luau",
                "shared = (shared or 0) + 1
return 'a'",
            ),
        ],
    );
    assert!(
        succeeded
            && stdout
                == "a	nil	5
",
        "{stdout}"
    );
}
