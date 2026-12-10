//! Exercise install, offline run/build, retries and rejected downloads at the CLI boundary.
#![allow(clippy::expect_used, clippy::unwrap_used)]
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Cursor, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    process::{Command, Output},
    thread::JoinHandle,
};

struct Releases {
    address: String,
    server: Option<JoinHandle<()>>,
}

impl Releases {
    fn new(routes: BTreeMap<String, Vec<u8>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let server = std::thread::spawn(move || {
            for socket in listener.incoming() {
                let mut socket = socket.unwrap();
                let mut reader = BufReader::new(socket.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let Some(path) = first.split_whitespace().nth(1) else {
                    break;
                };
                for line in reader.lines() {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                let body = routes.get(path);
                let status = if body.is_some() {
                    "200 OK"
                } else {
                    "404 Not Found"
                };
                let body = body.map_or(&[][..], Vec::as_slice);
                write!(
                    socket,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .unwrap();
                socket.write_all(body).unwrap();
            }
        });
        Self {
            address,
            server: Some(server),
        }
    }

    fn run(&self, root: &Path, args: &[&str]) -> Output {
        let url = format!("http://{}", self.address);
        Command::new(env!("CARGO_BIN_EXE_neoc"))
            .current_dir(root)
            .env("NEOC_GITHUB_API_URL", &url)
            .env("NEOC_GITHUB_URL", url)
            .env_remove("NEOC_ALLOW")
            .env("XDG_CACHE_HOME", root.join(".test-cache"))
            .env("XDG_CONFIG_HOME", root.join(".test-config"))
            .args(args)
            .output()
            .unwrap()
    }
}
impl Drop for Releases {
    fn drop(&mut self) {
        drop(TcpStream::connect(&self.address).unwrap());
        self.server.take().unwrap().join().unwrap();
    }
}

fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in files {
        writer
            .start_file(
                format!("published/{name}"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(text.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn installs_a_release_and_its_named_dependency_once_then_seals_offline() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path();
    fs::write(
        project.join(".config.luau"),
        "local name = 'helper'\nreturn { luau = { aliases = { [name] = './helper' } } }",
    )
    .unwrap();
    fs::write(project.join("helper.luau"), "return 'old alias'").unwrap();
    fs::write(project.join("main.luau"), "print(require('@helper'))").unwrap();
    let upstream = r#"return {package={name="paint", dependencies={batteries={rev="one",name="pigment",sourceKind="github",source="https://github.com/example/pigment"}}}}"#;
    let server = Releases::new(BTreeMap::from([
        (
            "/repos/example/paint/releases/latest".into(),
            br#"{"tag_name":"v1.2.3","assets":[]}"#.to_vec(),
        ),
        (
            "/example/paint/archive/v1.2.3.zip".into(),
            zip(&[
                ("loom.config.luau", upstream),
                ("src/init.luau", "return require('@batteries')"),
            ]),
        ),
        (
            "/example/pigment/archive/one.zip".into(),
            zip(&[("init.luau", "return 'ultramarine'")]),
        ),
    ]));
    let before = server.run(project, &["run", "main.luau"]);
    success(&before);
    assert_eq!(String::from_utf8_lossy(&before.stdout).trim(), "old alias");
    let install = || server.run(project, &["install", "example/paint"]);
    success(&install());
    let manifest = fs::read(project.join("loom.config.luau")).unwrap();
    // Lute's installer also extracts the release's development dotfiles.
    fs::write(project.join("Packages/pigment@one/.gitignore"), "tmp/").unwrap();
    success(&install());
    assert_eq!(
        fs::read(project.join("loom.config.luau")).unwrap(),
        manifest
    );
    assert!(!project.join(".luaurc").exists());
    fs::write(
        project.join("main.luau"),
        "print(require('@helper') .. ' ' .. require('@paint'))",
    )
    .unwrap();
    let out = server.run(project, &["run", "--no-prompt", "main.luau"]);
    success(&out);
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        "old alias ultramarine"
    );
    success(&server.run(project, &["build"]));
    let archive = fs::read_dir(project.join("dist"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let sealed = server.run(project, &["run", "--no-prompt", archive.to_str().unwrap()]);
    success(&sealed);
    assert_eq!(
        String::from_utf8_lossy(&sealed.stdout).trim(),
        "old alias ultramarine"
    );
}

#[test]
fn a_fresh_app_installs_its_declared_editor_definitions_and_seals() {
    let root = tempfile::tempdir().unwrap();
    let init = Command::new(env!("CARGO_BIN_EXE_neoc"))
        .current_dir(root.path())
        .args(["init", "consumer", "--kind", "app"])
        .output()
        .unwrap();
    success(&init);
    let app = root.path().join("consumer");
    let original = fs::read_to_string(app.join("loom.config.luau")).unwrap();
    let rev = original
        .split_once("rev = \"")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap();
    let prefix = if rev.starts_with("types-v") {
        ""
    } else {
        "tooling/neoc-types/types/"
    };
    let paths = ["neoc/fs.luau", "lute/fs.luau", "globals.d.luau"].map(|p| format!("{prefix}{p}"));
    let mut types: Vec<_> = paths.iter().map(|p| (p.as_str(), "return {}")).collect();
    if !prefix.is_empty() {
        types.push((
            "repository-only/ignore.luau",
            "error('other workspace code')",
        ));
    }
    let editor = fs::read(app.join(".vscode/settings.json")).unwrap();
    let server = Releases::new(BTreeMap::from([
        (format!("/flying-dice/neoc/archive/{rev}.zip"), zip(&types)),
        (
            "/example/tool/archive/v1.zip".into(),
            zip(&[("init.luau", "return 'painted'")]),
        ),
    ]));
    success(&server.run(&app, &["install", "example/tool@v1"]));
    let packages = app.join("Packages").join(format!("neoc-types@{rev}"));
    assert!(packages.join(&paths[0]).is_file());
    assert!(!packages.join("repository-only").exists());
    assert_eq!(fs::read(app.join(".vscode/settings.json")).unwrap(), editor);
    fs::write(app.join("main.luau"), "print(require('@tool'))").unwrap();
    let run = server.run(&app, &["run", "--no-prompt", "main.luau"]);
    success(&run);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "painted");
    success(&server.run(&app, &["build"]));
}

// The same inert, well-formed ELF used by the archive admission tests.
#[rustfmt::skip] // this shared fixture is formatted with its owning crate
#[path = "../../neoc-package/src/ntar/fixtures.rs"]
#[allow(dead_code)]
mod objects;

#[test]
fn a_checksumming_release_cannot_rename_another_modules_entry() {
    let root = tempfile::tempdir().unwrap();
    let module = objects::elf_with(
        0x3e,
        &["libc.so.6"],
        Some(neoc_abi::ABI),
        &["neoc_module_abi", "luaopen_wrong"],
    );
    let manifest = serde_json::json!({"name":"colour","version":"1.2.3","target":"x86_64-unknown-linux-gnu","abi":neoc_abi::ABI,"library":"neoc-colour.so","types":"types/colour.d.luau"});
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (path, data) in [
        ("neoc-colour.so", module),
        ("manifest.json", manifest.to_string().into_bytes()),
        ("types/colour.d.luau", b"return {}".to_vec()),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, path, data.as_slice()).unwrap();
    }
    let bytes = tar.into_inner().unwrap().finish().unwrap();
    let archive = "neoc-colour-1.2.3-x86_64-unknown-linux-gnu.tar.gz";
    let release = serde_json::json!({"tag_name":"v1.2.3","assets":[{"name":archive},{"name":format!("{archive}.sha256")}]});
    let base = "/example/colour/releases/download/v1.2.3";
    let server = Releases::new(BTreeMap::from([
        (
            "/repos/example/colour/releases/tags/v1.2.3".into(),
            release.to_string().into_bytes(),
        ),
        (
            format!("{base}/{archive}.sha256"),
            format!("{}  {archive}\n", neoc_package::ntar::sha256_hex(&bytes)).into_bytes(),
        ),
        (format!("{base}/{archive}"), bytes),
    ]));
    let output = server.run(
        root.path(),
        &["install", "example/colour@v1.2.3", "--target", "linux_x64"],
    );
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("has no `luaopen_colour`"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!root.path().join("Packages").exists());
}

#[test]
fn bad_native_checksum_leaves_existing_project_and_grants_intact() {
    let root = tempfile::tempdir().unwrap();
    let p = root.path();
    let alias = r#"{"aliases":{"ours":"./value"}}"#;
    fs::write(p.join(".luaurc"), alias).unwrap();
    fs::write(p.join("neoc.json"), r#"{"allow":[]}"#).unwrap();
    fs::write(p.join("value.luau"), "return 'unchanged'").unwrap();
    fs::write(p.join("main.luau"), "print(require('@ours'))").unwrap();
    let archive = "neoc-colour-1.2.3-x86_64-unknown-linux-gnu.tar.gz";
    let release = serde_json::json!({"tag_name":"v1.2.3","assets":[{"name":archive},{"name":format!("{archive}.sha256")}]});
    let base = "/example/colour/releases/download/v1.2.3";
    let server = Releases::new(BTreeMap::from([
        (
            "/repos/example/colour/releases/tags/v1.2.3".into(),
            release.to_string().into_bytes(),
        ),
        (format!("{base}/{archive}"), b"bad archive".to_vec()),
        (
            format!("{base}/{archive}.sha256"),
            format!("{}  {archive}\n", "0".repeat(64)).into_bytes(),
        ),
    ]));
    let output = server.run(
        p,
        &["install", "example/colour@1.2.3", "--target", "linux_x64"],
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("checksum does not match"));
    assert!(!p.join("Packages").exists());
    assert!(!p.join("loom.config.luau").exists());
    assert_eq!(fs::read_to_string(p.join(".luaurc")).unwrap(), alias);
    assert_eq!(
        fs::read_to_string(p.join("neoc.json")).unwrap(),
        r#"{"allow":[]}"#
    );
    let out = server.run(p, &["run", "--no-prompt", "main.luau"]);
    success(&out);
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "unchanged");
}
