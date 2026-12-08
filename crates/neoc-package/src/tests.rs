use super::*;
use neoc_vm_core::resolve::{DEFAULT_PATH, MemorySource};
use std::{io::Write as _, path::Path, sync::Arc};

fn tar_gz(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut builder =
        tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
    for (path, body) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append_data(&mut header, *path, *body).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (path, body) in files {
        writer.start_file(*path, options).unwrap();
        writer.write_all(body).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn paths(package: &Package) -> Vec<&str> {
    package.files().keys().map(String::as_str).collect()
}

#[test]
fn an_archive_is_the_directory_at_its_root_or_under_one_folder_and_hidden_files_are_left_out() {
    let flat =
        [("./neoc.json", &b"{}"[..]), ("./main.luau", b"return 1"), ("./lib/a.luau", b"x"), ("./.env", b"s")];
    let nested = [
        ("._app", &b"mac"[..]),
        ("app/neoc.json", b"{}"),
        ("app/._main.luau", b"mac"),
        ("app/main.luau", b"return 1"),
        ("app/.env", b"x"),
        ("app/.luaurc", b"{}"),
        ("app/.git/.luaurc", b"{}"),
        ("app/lib/.config.luau", b"return {}"),
        ("__MACOSX/app/x", b"m"),
    ];
    for (name, make) in [("tar.gz", tar_gz as fn(&[(&str, &[u8])]) -> Vec<u8>), ("zip", zip_of)] {
        let package = Package::from_bytes(&make(&flat)).unwrap();
        assert_eq!(paths(&package), ["lib/a.luau", "main.luau", "neoc.json"], "{name}");
        // NeoCloud's reading leaves every hidden file out, Luau's configuration files among them
        let package = Package::from_bytes(&make(&nested)).unwrap();
        assert_eq!(paths(&package), ["main.luau", "neoc.json"], "{name}");
        // `neoc run`'s keeps those outside a hidden folder
        let package = Package::from_bytes_with(&make(&nested), Configs::Keep).unwrap();
        assert_eq!(paths(&package), [".luaurc", "lib/.config.luau", "main.luau", "neoc.json"], "{name}");
    }
}

#[test]
fn too_many_entries_an_escaping_path_or_a_long_one_are_refused() {
    let many: Vec<(String, &[u8])> = (0..=MAX_ENTRIES).map(|n| (format!("f{n}"), &b""[..])).collect();
    let many: Vec<(&str, &[u8])> = many.iter().map(|(p, b)| (p.as_str(), *b)).collect();
    for bytes in [tar_gz(&many), zip_of(&many)] {
        assert!(Package::from_bytes(&bytes).unwrap_err().to_string().contains("more than"));
    }
    let long = "a/".repeat(MAX_PATH);
    assert!(Package::from_bytes(&tar_gz(&[(&long, b"x")])).unwrap_err().to_string().contains("over 240"));
    // the writers refuse `..`, so the name goes into the header's bytes
    let mut builder =
        tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
    let mut header = tar::Header::new_gnu();
    header.set_size(1);
    header.as_old_mut().name[..8].copy_from_slice(b"../evil\0");
    header.set_cksum();
    builder.append(&header, &b"x"[..]).unwrap();
    let hostile = builder.into_inner().unwrap().finish().unwrap();
    assert!(Package::from_bytes(&hostile).unwrap_err().to_string().contains("outside"));
    assert!(Package::from_bytes(&zip_of(&[("../evil", b"x")])).unwrap_err().to_string().contains("outside"));
    assert!(
        Package::from_bytes(&zip_of(&[("/etc/passwd", b"x")])).unwrap_err().to_string().contains("outside")
    );
}

#[test]
fn files_over_the_total_limit_are_refused_by_what_they_hold_not_what_they_declare() {
    let big = vec![b'a'; MAX_FILES / 2 + 1];
    let two = [("a.luau", &big[..]), ("b.luau", &big[..])];
    for bytes in [tar_gz(&two), zip_of(&two)] {
        assert!(Package::from_bytes(&bytes).unwrap_err().to_string().contains("over 32 MiB"));
    }
}

#[test]
fn a_directory_skips_links_hidden_files_and_what_the_reader_does_not_keep_but_shows_natives() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("lib")).unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("node_modules")).unwrap();
    for (path, body) in [
        ("main.luau", "return 1"),
        ("lib/a.luau", "x"),
        ("notes.md", "n"),
        (".git/HEAD", "h"),
        ("node_modules/x.luau", "n"),
        ("neoc.json", "{}"),
        ("lib/n.so", "elf"),
        (".luaurc", "{}"),
        (".git/.luaurc", "{}"),
    ] {
        std::fs::write(root.join(path), body).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/hosts", root.join("link.luau")).unwrap();
    let luau = |path: &str| Path::new(path).extension().is_some_and(|e| e == "luau");
    let package = Package::from_dir(root, &luau).unwrap();
    assert_eq!(paths(&package), ["lib/a.luau", "lib/n.so", "main.luau", "neoc.json"]);
    assert_eq!(package.natives(), ["lib/n.so"]);
    let package = Package::from_dir_with(root, &luau, Configs::Keep).unwrap();
    assert_eq!(paths(&package), [".luaurc", "lib/a.luau", "lib/n.so", "main.luau", "neoc.json"]);
    assert!(hidden(".luaurc") && hidden("lib/.config.luau"));
}

#[test]
fn a_directorys_files_all_count_against_the_size_limit_though_only_some_are_read() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("main.luau"), "return 1").unwrap();
    // a sparse file: it weighs nothing on disk and is not read
    std::fs::File::create(dir.path().join("blob.bin"))
        .unwrap()
        .set_len(u64::try_from(MAX_FILES).unwrap() + 1)
        .unwrap();
    let error =
        Package::from_dir(dir.path(), &|path| Path::new(path).extension().is_some_and(|e| e == "luau"))
            .unwrap_err()
            .to_string();
    assert!(error.contains("over 32 MiB"), "{error}");
}

#[test]
fn a_bundle_is_a_package_of_itself_and_a_plain_script_is_main() {
    let source = Arc::new(MemorySource::new([("main.luau".to_owned(), b"return 1".to_vec())]));
    let manifest = serde_json::from_str(r#"{"allow":["@neoc/json"]}"#).unwrap();
    let text = bundle::build("main.luau", source.as_ref(), DEFAULT_PATH, &manifest).unwrap().text;
    let package = Package::from_bytes(text.as_bytes()).unwrap();
    assert_eq!(package.manifest(&["neoc.json"]).unwrap().unwrap(), manifest);
    assert_eq!(package.read("main.luau").unwrap(), text.as_bytes());
    let script = Package::from_bytes(b"print('hi')").unwrap();
    assert_eq!(paths(&script), ["main.luau"]);
    assert!(script.manifest(MANIFESTS).unwrap().is_none());
    assert!(Package::from_bytes(&[0xff, 0xfe, 0x00]).is_err());
}

#[test]
fn the_manifest_and_the_entry() {
    let package = Package::from_files([("neocloud.json".to_owned(), br#"{"main":"src/app.luau"}"#.to_vec())]);
    assert!(package.manifest(&["neoc.json"]).unwrap().is_none());
    let manifest = package.manifest(MANIFESTS).unwrap().unwrap();
    assert_eq!(Package::entry(&manifest), "src/app.luau");
    assert_eq!(Package::entry(&Map::new()), "main.luau");
    let bad = Package::from_files([("neoc.json".to_owned(), b"[1]".to_vec())]);
    assert!(bad.manifest(MANIFESTS).unwrap_err().to_string().contains("not a JSON object"));
}

#[test]
fn names_that_are_packages() {
    for name in ["a.tar.gz", "A.TGZ", "a.zip", "a.luau"] {
        assert!(is_package_name(name), "{name}");
    }
    assert!(!is_package_name("a.txt") && !is_package_name("a.gz") && !is_archive_name("a.luau"));
    assert_eq!(package_stem("Notes-1.TAR.GZ"), "Notes-1");
    assert_eq!(package_stem("a.zip"), "a");
    assert_eq!(package_stem("plain"), "plain");
    assert!(is_native_file("n/x.DLL") && !is_native_file("x.luau"));
}

fn run_bundle(files: &[(&str, &str)], entry: &str) -> mlua::Result<String> {
    let source =
        Arc::new(MemorySource::new(files.iter().map(|(p, s)| ((*p).to_owned(), s.as_bytes().to_vec()))));
    let text = bundle::build(entry, source.as_ref(), DEFAULT_PATH, &Map::new()).unwrap().text;
    neoc_vm_core::make_engine().expect("engine").load(text).set_name("bundle.luau").eval::<String>()
}

#[test]
fn a_bundle_runs_and_each_module_runs_once() {
    let files = [
        (
            "main.luau",
            "local a = require('a')\nlocal b = require('b')\nreturn a.name .. b.name .. COUNT .. require('dir.c')",
        ),
        ("a.luau", "COUNT = (COUNT or 0) + 1\nlocal c = require('dir.c')\nreturn { name = 'a' .. c }"),
        ("b.luau", "local a = require('a')\nreturn { name = 'b' .. a.name }"),
        ("dir/c.luau", "return require('dir.d')"),
        ("dir/d.luau", "return 'd'"),
    ];
    assert_eq!(run_bundle(&files, "main.luau").unwrap(), "adbad1d");
}

#[test]
fn a_bundle_names_a_cycle_and_leaves_unknown_names_to_the_loaders() {
    let cycle = [
        ("main.luau", "return require('a')"),
        ("a.luau", "return require('b')"),
        ("b.luau", "return require('a')"),
    ];
    let error = run_bundle(&cycle, "main.luau").unwrap_err().to_string();
    assert!(error.contains("loop or previous error loading module 'a'"), "{error}");
    let unknown =
        run_bundle(&[("main.luau", "return require('nothing')")], "main.luau").unwrap_err().to_string();
    assert!(unknown.contains("module 'nothing' not found:"), "{unknown}");
}

/// `script` run as the chunk `chunk` in an engine whose `require` reads from `source`: what it returns, or the error.
fn run_reading(source: Arc<dyn neoc_vm_core::resolve::ModuleSource>, chunk: &str, script: &str) -> String {
    let config = neoc_vm_core::PackageConfig::default().reading(source);
    let lua = neoc_vm_core::package::make_engine(neoc_vm_core::Life::new(), &config).unwrap();
    lua.load(script).set_name(chunk).eval::<String>().unwrap_or_else(|e| e.to_string())
}

/// A package's `require` sees only the package's files (decision 014): a file outside it, there on disk and reached
/// by the same routes from a loose script, is not found from inside the package by an absolute alias the package
/// carries, by an alias to the file's own file-system root, by `..` past the package's root, by an absolute name, or by
/// an absolute `package.path`.
#[test]
fn a_package_reaches_no_file_on_disk_outside_its_root() {
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("outside.luau"), "return 'outside'").unwrap();
    let folder = outside.path().to_string_lossy().replace('\\', "/");
    // the folder's file-system root as this system reads it (`/`, a drive's `C:/`, a network share's `//server/share`)
    // and the rest of its path below that root
    let root = neoc_vm_core::resolve::PathStyle::NATIVE.root(&folder).unwrap();
    let below = folder[root.len()..].trim_start_matches('/');
    let config = format!(r#"{{"aliases": {{"outside": "{folder}", "root": "{root}"}}}}"#);
    let files = [("main.luau", "return 'main'"), (".luaurc", config.as_str())];
    // each route, whether a loose script reaches the file by it, and what a package is told instead
    let routes = [
        ("return require('@outside/outside')".to_owned(), true, "could not jump to alias"),
        (format!("return require('@root/{below}/outside')"), true, "could not jump to alias"),
        ("return require('../outside')".to_owned(), true, "could not get parent"),
        // a name with a separator is no file name in any source (Lua 5.1's loaders)
        (format!("return require('{folder}/outside')"), false, "not found"),
        (format!("package.path = '{folder}/?.luau' return require('outside')"), true, "not found"),
    ];

    // the file is there, and a loose script beside it reaches it by every route that can name a file
    let project = outside.path().join("project");
    std::fs::create_dir(&project).unwrap();
    for (path, text) in files {
        std::fs::write(project.join(path), text).unwrap();
    }
    let on_disk = Arc::new(neoc_vm_core::resolve::FsSource);
    let loose = format!("@{folder}/project/main.luau");
    for (script, reaches, _) in &routes {
        let answer = run_reading(on_disk.clone(), &loose, script);
        assert_eq!(answer == "outside", *reaches, "{script}: {answer}");
    }

    // the same files as a package reach nothing outside it
    let package = Package::from_files(files.iter().map(|(p, s)| ((*p).to_owned(), s.as_bytes().to_vec())));
    let package: Arc<dyn neoc_vm_core::resolve::ModuleSource> = Arc::new(package);
    for (script, _, refusal) in &routes {
        let answer = run_reading(package.clone(), "@main.luau", script);
        assert!(answer.contains(refusal), "{script}: {answer}");
    }
}
