//! `neoc bundle`, and `neoc run` of a directory, a `.zip` and a `.tar.gz`.

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::tempdir;

mod common;

const BIN: &str = env!("CARGO_BIN_EXE_neoc");

/// The files of a small app: its entry requires a module twice, and a library from `lib/` by its dotted name.
const APP: &[(&str, &str)] = &[
    ("neoc.json", r#"{ "allow": ["lib:json"] }"#),
    (
        "main.luau",
        "local json = require('lib:json')\nlocal a = require('counter')\nlocal b = require('counter')\n\
         print(a.next(), b.next(), require('lib.greet').hello('world'), json.object() ~= nil)",
    ),
    ("counter.luau", "print('counter loaded')\nlocal n = 0\nreturn { next = function() n += 1 return n end }"),
    ("lib/greet.luau", "return { hello = function(name) return 'hello ' .. name end }"),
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
    command.current_dir(cwd).args(args);
    if args.first() == Some(&"run") {
        command.arg("--no-prompt");
    }
    command.output().unwrap()
}

fn stdout(out: &Output) -> String {
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn tar_gz(under: &str) -> Vec<u8> {
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
    for (path, body) in APP {
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append_data(&mut header, format!("{under}{path}"), body.as_bytes()).unwrap();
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
    let built = stdout(&neoc(dir.path(), &["bundle", "main.luau", "-o", "app.luau"]));
    assert!(built.contains("built app.luau"), "{built}");
    let text = fs::read_to_string(dir.path().join("app.luau")).unwrap();
    // the header carries what neoc.json allows, and the files the entry requires are inside
    assert!(text.starts_with("--[[neoc-bundle 1\n") && text.contains("\"lib:json\""), "{text}");
    assert!(text.contains("__modules[\"counter.luau\"]") && text.contains("__modules[\"lib/greet.luau\"]"), "{text}");
    // run from an empty directory, with the sources gone: the bundle is all it needs
    let elsewhere = tempdir().unwrap();
    fs::copy(dir.path().join("app.luau"), elsewhere.path().join("app.luau")).unwrap();
    assert_eq!(stdout(&neoc(elsewhere.path(), &["run", "--allow", "lib:json", "app.luau"])), EXPECTED);
}

#[test]
fn a_directory_a_zip_and_a_tar_gz_run_with_the_permissions_of_their_neoc_json() {
    let dir = tempdir().unwrap();
    write_app(dir.path());
    let elsewhere = tempdir().unwrap();
    fs::write(elsewhere.path().join("app.zip"), zip()).unwrap();
    fs::write(elsewhere.path().join("flat.tar.gz"), tar_gz("")).unwrap();
    fs::write(elsewhere.path().join("nested.tgz"), tar_gz("app/")).unwrap();
    let dir_path = dir.path().to_string_lossy().into_owned();
    for target in [dir_path.as_str(), "app.zip", "flat.tar.gz", "nested.tgz"] {
        assert_eq!(stdout(&neoc(elsewhere.path(), &["run", target])), EXPECTED, "{target}");
    }
}

#[test]
fn a_package_loads_only_what_its_neoc_json_allows() {
    let elsewhere = tempdir().unwrap();
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, body) in [("neoc.json", r#"{ "allow": [] }"#), ("main.luau", "require('lib:json')")] {
        writer.start_file(path, zip::write::SimpleFileOptions::default()).unwrap();
        writer.write_all(body.as_bytes()).unwrap();
    }
    fs::write(elsewhere.path().join("app.zip"), writer.finish().unwrap().into_inner()).unwrap();
    let out = neoc(elsewhere.path(), &["run", "app.zip"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("lib:json"), "{}", String::from_utf8_lossy(&out.stderr));
    // and the flag grants it, as it does for a script
    assert!(neoc(elsewhere.path(), &["run", "app.zip", "--allow", "lib:json"]).status.success());
}

#[test]
fn a_package_without_its_entry_says_so() {
    let elsewhere = tempdir().unwrap();
    fs::create_dir(elsewhere.path().join("empty")).unwrap();
    fs::write(elsewhere.path().join("empty/neoc.json"), "{}").unwrap();
    let out = neoc(elsewhere.path(), &["run", "empty"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("there is no main.luau"), "{}", String::from_utf8_lossy(&out.stderr));
}

/// "Allow always" for a directory package writes that package's own `neoc.json`, not one in the working directory; for an
/// archive, which cannot be changed, it writes the trust store under the archive's hash, and a later run is not asked.
#[test]
fn allow_always_for_a_package_goes_to_its_own_neoc_json_or_the_trust_store() {
    let dir = tempdir().unwrap();
    fs::create_dir(dir.path().join("pkg")).unwrap();
    fs::write(dir.path().join("pkg/main.luau"), "print(require('lib:json').object() ~= nil)").unwrap();
    let config = tempdir().unwrap();
    let env = [("XDG_CONFIG_HOME", config.path().to_str().unwrap())];
    // `script` is not on every machine
    let Some(shown) = common::answer_prompt(dir.path(), &["run", "pkg"], &env, "a") else { return };
    assert!(shown.contains("neoc wants to load lib:json") && shown.contains("pkg/neoc.json"), "{shown}");
    assert!(fs::read_to_string(dir.path().join("pkg/neoc.json")).unwrap().contains("lib:json"));
    assert!(!dir.path().join("neoc.json").exists(), "the working directory is not the package's");

    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, body) in [("neoc.json", "{}"), ("main.luau", "print(require('lib:json').object() ~= nil)")] {
        writer.start_file(path, zip::write::SimpleFileOptions::default()).unwrap();
        writer.write_all(body.as_bytes()).unwrap();
    }
    fs::write(dir.path().join("app.zip"), writer.finish().unwrap().into_inner()).unwrap();
    let archive = ["run", "app.zip"];
    common::answer_prompt(dir.path(), &archive, &env, "a").unwrap();
    assert!(!dir.path().join("neoc.json").exists());
    let trusted: Vec<_> = fs::read_dir(config.path().join("neoc/trust")).unwrap().collect();
    assert_eq!(trusted.len(), 1, "one file, named for the archive's hash");
    let file = trusted[0].as_ref().unwrap().path();
    assert!(file.extension().is_some_and(|e| e == "json") && fs::read_to_string(&file).unwrap().contains("lib:json"));
    // the same archive is not asked again
    let again = Command::new(BIN).args(["run", "--no-prompt", "app.zip"]).envs(env).current_dir(dir.path()).output().unwrap();
    assert_eq!(stdout(&again), "true\n");
}
