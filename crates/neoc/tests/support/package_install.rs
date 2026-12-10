//! Published release fixtures for story 040. Each product operation uses the feature runner's CLI.
use super::Cli;
use cucumber::{given, then, when};
use std::{collections::BTreeMap, fs};

#[path = "package_releases.rs"]
mod fixtures;
#[path = "package_source.rs"]
mod source;
pub(super) use fixtures::Releases;
use fixtures::{native_archive, native_routes, zip};

fn serve(cli: &mut Cli, routes: BTreeMap<String, Vec<u8>>) {
    configure_host(cli, Releases::new(routes));
}

fn configure_host(cli: &mut Cli, server: Releases) {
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
    serve(cli, paint_routes());
}

fn paint_routes() -> BTreeMap<String, Vec<u8>> {
    let upstream = r#"return {package={name="paint", dependencies={batteries={rev="one",name="pigment",sourceKind="github",source="https://github.com/example/pigment"}}}}"#;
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
    ])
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
#[given(regex = r"^a native release with (.+)$")]
fn damaged_native(cli: &mut Cli, defect: String) {
    serve(cli, fixtures::damaged_native(&defect));
}
#[given(regex = r"^the project contains (.+)$")]
fn project_obstacle(cli: &mut Cli, obstacle: String) {
    let work = cli.work();
    let pigment = work.join("Packages/pigment@one");
    match obstacle.as_str() {
        "an invalid UTF-8 alias file" => fs::write(work.join(".luaurc"), [0xff]).unwrap(),
        "an oversized alias file" => {
            fs::write(work.join(".luaurc"), vec![b' '; 256 * 1024 + 1]).unwrap();
        }
        "a directory at the lock path" => {
            let lock = work.join(".neoc-install.lock");
            fs::create_dir(&lock).unwrap();
            fs::write(lock.join("mine"), "my file").unwrap();
        }
        "a file at the Packages path" => fs::write(work.join("Packages"), "my file").unwrap(),
        "a file at the dependency path" => {
            fs::create_dir(work.join("Packages")).unwrap();
            fs::write(pigment, "my file").unwrap();
        }
        "an extra installed source file" | "a renamed installed entry" => {
            fs::create_dir_all(&pigment).unwrap();
            if obstacle == "an extra installed source file" {
                fs::write(pigment.join("init.luau"), "return 'ultramarine'").unwrap();
                fs::write(pigment.join("extra.luau"), "return 42").unwrap();
            } else {
                fs::write(pigment.join("renamed.luau"), "return 'ultramarine'").unwrap();
            }
        }
        "an alias pointing elsewhere" => {
            fs::write(work.join(".luaurc"), r#"{"aliases":{"PAINT":"./mine"}}"#).unwrap();
        }
        "a different installed dependency name" => {
            fs::create_dir_all(work.join("Packages/other@v1.2.3")).unwrap();
            fs::write(work.join("loom.config.luau"),
                "return {package={name='app',dependencies={paint={name='other',rev='v1.2.3',source='https://github.com/example/paint',sourceKind='github'}}}}").unwrap();
        }
        "a different declared source" => {
            fs::create_dir_all(work.join("Packages/paint@my-pin")).unwrap();
            fs::write(work.join("loom.config.luau"),
                "return {package={name='app',dependencies={paint={rev='my-pin',source='https://github.com/other/paint',sourceKind='github'}}}}").unwrap();
        }
        other => panic!("unknown project fixture: {other}"),
    }
}
#[given("a source release named std")]
fn std_release(cli: &mut Cli) {
    serve(
        cli,
        BTreeMap::from([(
            "/example/std/archive/v1.zip".into(),
            zip(&[("init.luau", "return 'installed'")]),
        )]),
    );
}

#[given(regex = r"^a drawing package with (.+)$")]
fn drawing_graph(cli: &mut Cli, problem: String) {
    let pigment =
        "name='pigment',sourceKind='github',source='https://github.com/example/pigment',rev='v1'";
    let deps = match problem.as_str() {
        "two sources sharing one install folder" => format!(
            "first={{{pigment}}}, second={{{}}}",
            pigment.replace("example/pigment", "other/pigment")
        ),
        "a dependency shadowing its root alias" => format!("Drawing={{{pigment}}}"),
        "too many files across its releases" => format!("pigment={{{pigment}}}"),
        other => panic!("unknown graph fixture: {other}"),
    };
    let drawing = format!("return {{package={{name='drawing',dependencies={{{deps}}}}}}}");
    let mut routes = BTreeMap::from([
        (
            "/example/drawing/archive/v1.zip".into(),
            zip(&[("loom.config.luau", &drawing), ("init.luau", "return {}")]),
        ),
        (
            "/other/pigment/archive/v1.zip".into(),
            zip(&[("init.luau", "return 'blue'")]),
        ),
    ]);
    let pigment = if problem == "too many files across its releases" {
        let names = (0..neoc_package::MAX_ENTRIES - 1)
            .map(|n| format!("colour{n}.luau"))
            .collect::<Vec<_>>();
        let files = names
            .iter()
            .map(|name| (name.as_str(), "return {}"))
            .collect::<Vec<_>>();
        zip(&files)
    } else {
        zip(&[("init.luau", "return 'red'")])
    };
    routes.insert("/example/pigment/archive/v1.zip".into(), pigment);
    serve(cli, routes);
}
#[given("a pinned source archive transfer is interrupted")]
fn interrupted_download(cli: &mut Cli) {
    let path = "/example/tool/archive/v1.zip".to_owned();
    let server = Releases::serve(
        BTreeMap::from([(path.clone(), b"partial".to_vec())]),
        Some(path),
    );
    configure_host(cli, server);
}

#[given("a release for the native module libcolour")]
fn libcolour_release(cli: &mut Cli) {
    let name = "libcolour";
    let triple = "x86_64-unknown-linux-gnu";
    let library = objects::elf_with(
        0x3e,
        &["libc.so.6"],
        Some(neoc_abi::ABI),
        &["neoc_module_abi", "luaopen_libcolour"],
    );
    let archive = native_archive(name, triple, "so", library);
    let digest = neoc_package::ntar::sha256_hex(&archive);
    serve(cli, native_routes(name, triple, archive, &digest));
}
#[cfg(unix)]
#[given("the ink release contains a large colour sample")]
fn ink_sample(cli: &mut Cli) {
    serve(
        cli,
        BTreeMap::from([(
            "/example/ink/archive/v1.zip".into(),
            fixtures::ink_with_sample(),
        )]),
    );
}

#[cfg(unix)]
#[when("I install ink under the shell's file size limit")]
fn install_under_limit(cli: &mut Cli) {
    cli.run_path(
        "/bin/sh".into(),
        &[
            "-c".into(),
            fixtures::LIMIT_FILE_SIZE.into(),
            "sh".into(),
            super::neoc_binary().display().to_string(),
            "install".into(),
            "example/ink@v1".into(),
        ],
    );
}
#[path = "package_project.rs"]
mod project_fixture;

#[given(regex = r"^a JSON alias file nearly fills (220|256) KiB$")]
fn crowded_aliases(cli: &mut Cli, kib: usize) {
    fs::write(
        cli.work().join(".luaurc"),
        project_fixture::crowded_aliases(kib),
    )
    .unwrap();
}

#[given(regex = r"^a Loom manifest is (255|256) KiB$")]
fn long_manifest(cli: &mut Cli, kib: usize) {
    fs::write(
        cli.work().join("loom.config.luau"),
        project_fixture::long_manifest(kib),
    )
    .unwrap();
}
#[cfg(unix)]
#[given("a Unix project with a local source file")]
fn owner_project(cli: &mut Cli) {
    cli.root = project_fixture::unix::project();
    fs::write(cli.work().join("main.luau"), "return 42").unwrap();
    record(cli, "main.luau".into());
}

#[cfg(unix)]
fn install_as_owner(cli: &mut Cli) {
    let mut cmd = project_fixture::unix::command(cli.root.path(), &super::neoc_binary());
    cmd.args(["install", "example/paint"])
        .envs(cli.env.iter().cloned());
    let out = super::output_within(&mut cmd, None, cli.deadline).unwrap();
    cli.run = Some(super::Run {
        status: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    });
}

#[cfg(unix)]
#[when(regex = r"^the project owner installs paint with (.+)$")]
fn restricted_install(cli: &mut Cli, obstacle: String) {
    let _restricted = if obstacle == "an unreadable installed dependency" {
        project_fixture::unix::unreadable_package(
            &cli.work(),
            "pigment@one",
            "init.luau",
            "return 'ultramarine'",
        )
    } else {
        project_fixture::unix::restrict(&cli.work(), &obstacle)
    };
    install_as_owner(cli);
}

#[cfg(unix)]
#[when("the project owner retries with write access")]
fn retry_as_owner(cli: &mut Cli) {
    install_as_owner(cli);
}
#[cfg(unix)]
#[when(regex = r"^the owner installs paint and the filesystem starts (.+) during the download$")]
fn interrupted_permissions(cli: &mut Cli, obstacle: String) {
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    };

    let project = cli.work();
    project_fixture::unix::prepare_download(&project, &obstacle);
    let pending = AtomicBool::new(true);
    let restricted = Arc::new(Mutex::new(None));
    let guard = Arc::clone(&restricted);
    let server = Releases::before_response(paint_routes(), None, move |path| {
        if path == "/example/paint/archive/v1.2.3.zip" && pending.swap(false, Ordering::SeqCst) {
            *guard.lock().unwrap() = Some(project_fixture::unix::restrict(&project, &obstacle));
        }
    });
    configure_host(cli, server);
    install_as_owner(cli);
    drop(
        restricted
            .lock()
            .unwrap()
            .take()
            .expect("the fixture served the release"),
    );
    let owner_note = cli.work().join("Packages/owner-note.txt");
    if cli.work().join("Packages").exists() {
        assert_eq!(fs::read_to_string(owner_note).unwrap(), "kept");
    }
}

#[cfg(unix)]
#[when("I invoke neoc install from a retired working directory")]
fn retired_working_directory(cli: &mut Cli) {
    cli.run_path(
        "/bin/sh".into(),
        &[
            "-c".into(),
            r#"mkdir retired && cd retired && rmdir ../retired && exec "$@""#.into(),
            "sh".into(),
            super::neoc_binary().display().to_string(),
            "install".into(),
            "example/paint".into(),
        ],
    );
}
#[cfg(unix)]
#[given("a JSON alias file contains 220 KiB of whitespace")]
fn padded_aliases(cli: &mut Cli) {
    fs::write(
        cli.work().join(".luaurc"),
        project_fixture::padded_aliases(),
    )
    .unwrap();
}

#[cfg(unix)]
#[when("I install paint with a per-file limit of 192 KiB")]
fn install_with_config_limit(cli: &mut Cli) {
    cli.run_path(
        "python3".into(),
        &project_fixture::limit_args(&super::neoc_binary(), &["install", "example/paint"]),
    );
}
