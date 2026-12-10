//! Published release fixtures for story 040. Each product operation uses the feature runner's CLI.
use super::Cli;
use cucumber::{given, then, when};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Cursor, Write},
    net::{TcpListener, TcpStream},
    thread::JoinHandle,
};

#[derive(Debug)]
pub(super) struct Releases {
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
                let mut credential = false;
                for line in reader.lines() {
                    let header = line.unwrap();
                    if header.is_empty() {
                        break;
                    }
                    credential |= header
                        .split_once(':')
                        .is_some_and(|(key, _)| key.eq_ignore_ascii_case("authorization"));
                }
                let body = routes.get(path);
                let status = if credential {
                    "403 Forbidden"
                } else if body.is_some() {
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

fn serve(cli: &mut Cli, routes: BTreeMap<String, Vec<u8>>) {
    let server = Releases::new(routes);
    let url = format!("http://{}", server.address);
    cli.env.push(("NEOC_GITHUB_API_URL".into(), url.clone()));
    cli.env.push(("NEOC_GITHUB_URL".into(), url));
    cli.env.push((
        "XDG_CACHE_HOME".into(),
        cli.root.path().join("cache").display().to_string(),
    ));
    cli.releases = Some(server);
}

#[when("the package release host goes offline")]
fn stop_releases(cli: &mut Cli) {
    assert!(
        cli.releases.take().is_some(),
        "no fixture release host was serving"
    );
}

#[given(regex = r"^I record the file `([^`]+)`$")]
fn record(cli: &mut Cli, file: String) {
    let to = cli.root.path().join("recorded").join(&file);
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    fs::copy(cli.work().join(file), to).unwrap();
}

#[then(regex = r"^the file `([^`]+)` matches its recorded bytes$")]
fn matches_record(cli: &mut Cli, file: String) {
    assert_eq!(
        fs::read(cli.work().join(&file)).unwrap(),
        fs::read(cli.root.path().join("recorded").join(&file)).unwrap(),
        "{file} changed"
    );
}

#[given("the paint release depends on pigment under the alias batteries")]
fn paint_release(cli: &mut Cli) {
    let upstream = r#"return {package={name="paint", dependencies={batteries={rev="one",name="pigment",sourceKind="github",source="https://github.com/example/pigment"}}}}"#;
    serve(
        cli,
        BTreeMap::from([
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
        ]),
    );
}

#[when("I execute the sealed app from dist")]
fn run_archive(cli: &mut Cli) {
    let project = cli.work().join(&cli.folder);
    let mut artifacts = fs::read_dir(project.join("dist")).unwrap();
    let path = artifacts.next().unwrap().unwrap().path();
    assert!(artifacts.next().is_none(), "expected one sealed archive");
    cli.run(
        "neoc",
        &[
            "run".into(),
            "--no-prompt".into(),
            path.display().to_string(),
        ],
    );
}

fn scaffold_types(cli: &Cli) -> (String, &'static str) {
    let app = cli.work().join(&cli.folder);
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

    (rev.to_owned(), prefix)
}

#[given("the tool release and the scaffold's pinned editor definitions are available")]
fn scaffold_release(cli: &mut Cli) {
    let (rev, prefix) = scaffold_types(cli);
    let paths = ["neoc/fs.luau", "lute/fs.luau", "globals.d.luau"].map(|p| format!("{prefix}{p}"));
    let mut types: Vec<_> = paths.iter().map(|p| (p.as_str(), "return {}")).collect();
    if !prefix.is_empty() {
        types.push((
            "repository-only/ignore.luau",
            "error('other workspace code')",
        ));
    }

    serve(
        cli,
        BTreeMap::from([
            (format!("/flying-dice/neoc/archive/{rev}.zip"), zip(&types)),
            (
                "/example/tool/archive/v1.zip".into(),
                zip(&[("init.luau", "return 'painted'")]),
            ),
        ]),
    );
}

#[then(
    "the editor definitions are installed at the scaffold's aliases without unrelated repository files"
)]
fn installed_types(cli: &mut Cli) {
    let project = cli.work().join(&cli.folder);
    let (rev, prefix) = scaffold_types(cli);
    let package = project.join("Packages").join(format!("neoc-types@{rev}"));
    let aliases: serde_json::Value =
        serde_json::from_slice(&fs::read(project.join(".luaurc")).unwrap()).unwrap();
    for alias in ["neoc", "lute"] {
        let expected = package.join(prefix).join(alias).join("fs.luau");
        let resolved = project
            .join(aliases["aliases"][alias].as_str().unwrap())
            .join("fs.luau");
        assert_eq!(
            fs::canonicalize(expected).unwrap(),
            fs::canonicalize(resolved).unwrap()
        );
    }
    assert!(package.join(prefix).join("globals.d.luau").is_file());
    assert!(!package.join("repository-only").exists());
}

// The same inert, well-formed ELF used by the archive admission tests.
#[rustfmt::skip] // this shared fixture is formatted with its owning crate
#[path = "../../../neoc-package/src/ntar/fixtures.rs"]
#[allow(dead_code)]
mod objects;


fn wrong_entry() -> Vec<u8> {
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

    tar.into_inner().unwrap().finish().unwrap()
}

#[given(
    regex = r"^the colour native release (has a wrong checksum|is checksummed but exports luaopen_wrong)$"
)]
fn colour_release(cli: &mut Cli, fixture: String) {
    let (bytes, checksum) = if fixture == "has a wrong checksum" {
        (b"bad archive".to_vec(), "0".repeat(64))
    } else {
        let bytes = wrong_entry();
        let digest = neoc_package::ntar::sha256_hex(&bytes);
        (bytes, digest)
    };
    let archive = "neoc-colour-1.2.3-x86_64-unknown-linux-gnu.tar.gz";
    let release = serde_json::json!({"tag_name":"v1.2.3","assets":[{"name":archive},{"name":format!("{archive}.sha256")}]});
    let base = "/example/colour/releases/download/v1.2.3";
    serve(
        cli,
        BTreeMap::from([
            (
                "/repos/example/colour/releases/tags/v1.2.3".into(),
                release.to_string().into_bytes(),
            ),
            (
                format!("{base}/{archive}.sha256"),
                format!("{checksum}  {archive}\n").into_bytes(),
            ),
            (format!("{base}/{archive}"), bytes),
        ]),
    );
}
