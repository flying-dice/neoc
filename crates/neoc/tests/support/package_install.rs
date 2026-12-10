//! Published release fixtures for story 040. Each product operation uses the feature runner's CLI.
use super::Cli;
use cucumber::{given, then, when};
use std::{collections::BTreeMap, fs};

#[path = "package_releases.rs"]
mod fixtures;
pub(super) use fixtures::Releases;
use fixtures::{native_archive, native_routes, zip};

fn serve(cli: &mut Cli, routes: BTreeMap<String, Vec<u8>>) {
    let server = Releases::new(routes);
    let url = server.url();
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

#[cfg(windows)]
#[given(regex = r"^the alias file is (read-only|writable)$")]
fn alias_permissions(cli: &mut Cli, access: String) {
    let path = cli.work().join(".luaurc");
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(access == "read-only");
    fs::set_permissions(path, permissions).unwrap();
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

#[given("the package host has incomplete releases")]
fn incomplete_releases(cli: &mut Cli) {
    serve(cli, fixtures::incomplete());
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
    native_archive("colour", "x86_64-unknown-linux-gnu", "so", module)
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
    serve(
        cli,
        native_routes("colour", "x86_64-unknown-linux-gnu", bytes, &checksum),
    );
}

#[cfg(unix)]
#[given("the Luau greeting release depends on a native greetings library")]
fn greeting_release(cli: &mut Cli) {
    let triple = if cfg!(target_os = "macos") {
        "aarch64-apple-darwin"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64-unknown-linux-gnu"
    } else {
        "x86_64-unknown-linux-gnu"
    };
    let module = super::native_fixture("");
    let bytes = native_archive(
        "hello_native",
        triple,
        module.extension().unwrap().to_str().unwrap(),
        fs::read(&module).unwrap(),
    );
    let checksum = neoc_package::ntar::sha256_hex(&bytes);
    let mut routes = native_routes("hello_native", triple, bytes, &checksum);
    routes.insert(
        "/example/greeting/archive/v1.zip".into(),
        zip(&[
            ("loom.config.luau", "return { package = { name = 'greeting', dependencies = { greetings = { name = 'hello_native', sourceKind = 'github', source = 'https://github.com/example/hello_native', rev = 'v1.2.3' } } } }"),
            ("init.luau", "return require('@greetings').greet"),
        ]),
    );
    serve(cli, routes);
}
