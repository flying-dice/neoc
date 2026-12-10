use super::{Asset, Github, ReleaseApi, Source, project_dependencies, requested};
use neoc_package::ntar::Target;
use std::collections::BTreeMap;

#[path = "../../../tests/support/package_releases.rs"]
mod fixtures;

#[rustfmt::skip]
#[path = "../../../../neoc-package/src/ntar/fixtures.rs"]
#[allow(dead_code)]
mod objects;

fn release_host(routes: BTreeMap<String, Vec<u8>>) -> (fixtures::Releases, Github) {
    let server = fixtures::Releases::new(routes);
    let mut github = Github::new().unwrap();
    github.api = ReleaseApi::Override(server.url());
    github.web = server.url();
    (server, github)
}

// Exercise the real entry without changing the current directory or environment of other unit tests.
#[test]
fn failed_dependency_graphs_leave_the_project_intact_and_can_be_retried() {
    use std::{env, fs, process::Command};
    const PHASE: &str = "NEOC_UNIT_INSTALL_PHASE";
    if let Ok(phase) = env::var(PHASE) {
        verify_install_phase(&phase);
        return;
    }
    let project = tempfile::tempdir().unwrap();
    fs::write(project.path().join("neoc.json"), r#"{"allow":[]}"#).unwrap();
    let archive = |manifest: &str| {
        fixtures::zip(&[("loom.config.luau", manifest), ("init.luau", "return 1")])
    };
    let root = archive(
        "return {package={name='drawing', dependencies={pigment={sourceKind='github',source='https://github.com/team/pigment',rev='v1'}}}}",
    );
    let conflict = archive(
        "return {package={name='pigment', dependencies={other={name='pigment',sourceKind='github',source='https://github.com/team/pigment',rev='v1'}}}}",
    );
    let mut routes = BTreeMap::from([
        (
            "/team/std/archive/v1.zip".into(),
            fixtures::zip(&[("init.luau", "return 42")]),
        ),
        ("/team/drawing/archive/v1.zip".into(), root),
        ("/team/conflict/archive/v1.zip".into(), conflict),
    ]);
    routes.extend(fixtures::incomplete());
    routes.extend(fixtures::drawing_graph(
        "too many files across its releases",
    ));
    #[cfg(unix)]
    routes.insert(
        "/example/ink/archive/v1.zip".into(),
        fixtures::ink_with_sample(),
    );
    let phases = [
        "missing",
        "available",
        #[cfg(unix)]
        "limited",
    ];
    for phase in phases {
        if phase == "available" {
            routes.insert(
                "/team/pigment/archive/v1.zip".into(),
                fixtures::zip(&[("init.luau", "return 'red'")]),
            );
        }
        let host = fixtures::Releases::new(routes.clone());
        let executable = env::current_exe().unwrap();
        let mut child = Command::new(&executable);
        #[cfg(unix)]
        if phase == "limited" {
            child = Command::new("/bin/sh");
            child
                .args(["-c", fixtures::LIMIT_FILE_SIZE, "sh"])
                .arg(executable);
        }
        let result = child
            .args(["--exact", std::thread::current().name().unwrap()])
            .current_dir(project.path())
            .env(PHASE, phase)
            .env("NEOC_GITHUB_API_URL", host.url())
            .env("NEOC_GITHUB_URL", host.url())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{} {}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }
}

fn verify_install_phase(phase: &str) {
    use crate::install::{Install, run};
    use std::fs;

    let install = |name: &str, target: Option<&str>| {
        run(&Install {
            name: name.into(),
            target: target.map(str::to_owned),
        })
    };
    let config =
        || ["loom.config.luau", ".luaurc", "neoc.json"].map(|file| fs::read(file).unwrap());
    if phase == "missing" {
        assert_eq!(
            install("team/std@v1", None).unwrap(),
            "team/std@v1 as ./Packages/std@v1"
        );
    }
    let original = config();
    if phase == "limited" {
        let failure = install("example/ink@v1", None).unwrap_err();
        assert!(failure.contains("samples/colours.txt"), "{failure}");
        assert_eq!(config(), original);
        assert!(!std::path::Path::new("Packages/ink@v1").exists());
        return;
    }
    let refusals = if phase == "missing" {
        vec![
            ("team/drawing@v1", Some("unknown"), "unknown target"),
            ("team/tool@extra-separator", None, "invalid package path"),
            ("team/missing@v1", None, "/team/missing/archive/v1.zip"),
            ("team/drawing@v1", None, "/team/pigment/archive/v1.zip"),
        ]
    } else {
        vec![
            (
                "team/conflict@v1",
                None,
                "multiple sources would install pigment@v1",
            ),
            (
                "example/drawing@v1",
                None,
                "dependency graph exceeds the package limits",
            ),
        ]
    };
    for (request, target, expected) in refusals {
        let error = install(request, target).unwrap_err();
        assert!(error.contains(expected), "{error}");
        assert_eq!(config(), original);
        assert_eq!(fs::read_dir("Packages").unwrap().count(), 1);
        assert_eq!(fs::read("Packages/std@v1/init.luau").unwrap(), b"return 42");
    }
    if phase == "available" {
        // An editor can declare a package before the developer installs it. The direct request and
        // the project's declaration refer to the same missing package and must share one download.
        let old = fs::read_to_string("loom.config.luau").unwrap();
        let declared = format!(
            "local project=(function()\n{old}\nend)()\nproject.package.dependencies.drawing={{rev='v1',source='https://github.com/team/drawing',sourceKind='github'}}\nreturn project"
        );
        fs::write("loom.config.luau", &declared).unwrap();
        assert_eq!(
            install("team/drawing@v1", Some("linux_x64")).unwrap(),
            "team/drawing@v1 as @drawing"
        );
        assert_eq!(
            fs::read("Packages/pigment@v1/init.luau").unwrap(),
            b"return 'red'"
        );
        assert_eq!(fs::read_to_string("loom.config.luau").unwrap(), declared);
        let installed = config();
        assert_eq!(
            install("team/drawing@v1", None).unwrap(),
            "team/drawing@v1 as @drawing"
        );
        assert_eq!(config(), installed);
    }
}

#[test]
fn a_source_pin_without_release_metadata_installs_its_src_entry_and_literal_dependencies() {
    let manifest = "return {package={name='tool',dependencies={alias={name='colour',source='https://github.com/team/colour',sourceKind='github',rev='one'}}}}";
    let routes = BTreeMap::from([(
        "/team/tool/archive/main.zip".into(),
        fixtures::zip(&[
            ("loom.config.luau", manifest),
            ("src/init.luau", "return require('@alias')"),
        ]),
    )]);
    let (_server, host) = release_host(routes);
    let pkg = host
        .download("team/tool", Some("main"), None, Target::LinuxX64)
        .unwrap();
    assert_eq!(pkg.name, "tool");
    assert_eq!(pkg.entry, "/src");
    assert_eq!(pkg.files["src/init.luau"], b"return require('@alias')");
    let [child] = pkg.children.as_slice() else {
        panic!("expected one transitive dependency")
    };
    assert_eq!(
        (
            child.name.as_str(),
            child.alias.as_str(),
            child.source.rev.as_str()
        ),
        ("colour", "alias", "one")
    );
}

#[test]
fn a_prebuilt_dependency_is_installed_at_its_loom_name_with_the_native_library_entry() {
    let target = Target::LinuxX64;
    let triple = "x86_64-unknown-linux-gnu";
    for (name, stem) in [("colour", "colour"), ("libcolour", "liblibcolour")] {
        let module = objects::elf_with(
            0x3e,
            &["libc.so.6"],
            Some(neoc_abi::ABI),
            &["neoc_module_abi", &format!("luaopen_{name}")],
        );
        let archive = fixtures::native_archive(name, triple, "so", module.clone());
        let checksum = neoc_package::ntar::sha256_hex(&archive);
        let (_server, host) =
            release_host(fixtures::native_routes(name, triple, archive, &checksum));
        let repo = format!("example/{name}");
        let direct = host.download(&repo, Some("v1.2.3"), None, target).unwrap();
        assert_eq!(direct.name, name);
        let pkg = host
            .download(&repo, Some("v1.2.3"), Some("drawing"), target)
            .unwrap();
        assert_eq!(pkg.name, "drawing");
        assert_eq!(pkg.entry, format!("/native/linux_x64/{stem}"));
        assert_eq!(pkg.files[&format!("native/linux_x64/{stem}.so")], module);
        assert!(pkg.files.contains_key(&format!("types/{name}.d.luau")));
        assert!(pkg.children.is_empty());
    }
}

#[test]
fn missing_releases_mismatched_tags_and_incomplete_source_downloads_name_the_failure() {
    let (_server, host) = release_host(fixtures::incomplete());
    for (pin, expected) in [
        (None, "404"),
        (Some("v1"), "release names v2"),
        (Some("v3"), "release tags/v3"),
        (Some("main"), "expected a source zip"),
        (Some("binary"), "publish a native release"),
        (Some("corrupt"), "team/tool@corrupt"),
        (Some("syntax"), "loom.config.luau"),
        (Some("shape"), "loom.config.luau"),
        (Some("local"), "unsupported source kind"),
        (Some("other-host"), "needs a public GitHub source"),
        (Some("invalid-alias"), "invalid repository, package name"),
    ] {
        let error = host
            .download("team/tool", pin, None, Target::LinuxX64)
            .err()
            .unwrap();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn only_cli_semantic_versions_gain_a_v_and_the_user_can_override_a_short_name_pin() {
    for (input, repo, rev) in [
        ("owner/tool", "owner/tool", None),
        ("owner/tool@1.2.3-rc.1", "owner/tool", Some("v1.2.3-rc.1")),
        ("owner/tool@build.2.3", "owner/tool", Some("build.2.3")),
        ("HYPER@v2", "flying-dice/neoc-vnd-hyper", Some("v2")),
        (
            "flipbookbatteries",
            "flipbook-labs/flipbook-batteries",
            Some("v0.9.0"),
        ),
    ] {
        let (actual, revision) = requested(input).unwrap();
        assert_eq!((actual.as_str(), revision.as_deref()), (repo, rev));
    }
    for invalid in ["unknown", "owner/repo@", "owner/", "owner/repo/sub"] {
        assert!(requested(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn loom_keeps_literal_revisions_and_distinguishes_a_local_alias_from_the_package_name() {
    let manifest = "return {package = {name = 'app', dependencies = {draw = {
        name = 'colour', source = 'https://github.com/team/colour.git/', rev = '1.2.3', sourceKind = 'github'
    }}}}";
    let deps = project_dependencies(manifest).unwrap();
    let error = project_dependencies("return { package = {version = '1.0.0'} }")
        .err()
        .unwrap();
    assert!(
        error.contains("loom.config.luau") && error.contains("missing field"),
        "{error}"
    );
    let [dep] = deps.as_slice() else {
        panic!("expected one declared dependency")
    };
    assert_eq!(dep.alias, "draw");
    assert_eq!(dep.name, "colour");
    assert_eq!(dep.source.repo, "team/colour");
    assert_eq!(dep.source.rev, "1.2.3");
    for (bad, expected) in [
        (
            manifest.replace("sourceKind = 'github'", "sourceKind = 'local'"),
            "unsupported source kind",
        ),
        (
            manifest.replace("https://github.com", "https://example.org"),
            "needs a public GitHub source",
        ),
    ] {
        let error = project_dependencies(&bad).err().unwrap();
        assert!(
            error.contains("draw") && error.contains(expected),
            "{error}"
        );
    }
}

#[test]
fn native_selection_requires_one_archive_of_the_requested_version_and_its_own_checksum() {
    let host = Github::new().unwrap();
    let source = Source {
        repo: "team/colour".into(),
        rev: "v1.2.3".into(),
    };
    let archive = "neoc-colour-1.2.3-aarch64-unknown-linux-gnu.tar.gz";
    let wrong_version = archive.replace("1.2.3", "1.2.2");
    let wrong_name = archive.replace("colour", "3colours");
    for (target, names, expected) in [
        (
            Target::LinuxArm64,
            vec![wrong_version.as_str()],
            "expected one native archive",
        ),
        (
            Target::MacosArm64,
            vec![archive],
            "expected one native archive",
        ),
        (
            Target::WindowsX64,
            vec![archive],
            "not supported on Windows",
        ),
        (
            Target::LinuxArm64,
            vec![archive, archive],
            "expected one native archive",
        ),
        (
            Target::LinuxArm64,
            vec![wrong_name.as_str()],
            "not a native module identifier",
        ),
        (
            Target::LinuxArm64,
            vec![archive, "other.tar.gz.sha256"],
            "missing neoc-colour-1.2.3-aarch64-unknown-linux-gnu.tar.gz.sha256",
        ),
    ] {
        let assets = names
            .into_iter()
            .map(|name| Asset { name: name.into() })
            .collect::<Vec<_>>();
        let error = host.native(source.clone(), &assets, target).err().unwrap();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn release_metadata_and_published_files_must_describe_one_usable_native_library() {
    for (defect, target, expected) in [
        (
            "only a health report",
            Target::LinuxArm64,
            "expected one native archive",
        ),
        (
            "only a checksum",
            Target::MacosArm64,
            "expected one native archive",
        ),
        (
            "no published checksum",
            Target::LinuxX64,
            "missing neoc-colour",
        ),
        (
            "a stale checksum",
            Target::LinuxX64,
            "checksum does not match",
        ),
        (
            "an oversized checksum",
            Target::LinuxX64,
            "download exceeds 4096 bytes",
        ),
        (
            "another archive's digest",
            Target::LinuxX64,
            "expected one sha256 naming",
        ),
        (
            "an uncompressed archive",
            Target::LinuxX64,
            "expected a gzip archive",
        ),
        ("a truncated archive", Target::LinuxX64, "tar.gz"),
        ("an unreadable manifest", Target::LinuxX64, "manifest.json"),
        (
            "a stale release manifest",
            Target::LinuxX64,
            "contents disagree",
        ),
        (
            "an absent library",
            Target::LinuxX64,
            "missing neoc-colour.so",
        ),
        (
            "a text library",
            Target::LinuxX64,
            "binary is not a native library",
        ),
    ] {
        let (_server, host) = release_host(fixtures::damaged_native(defect));
        let error = host
            .download("example/colour", Some("v1.2.3"), None, target)
            .err()
            .unwrap();
        assert!(error.contains(expected), "{defect}: {error}");
    }
}

#[test]
fn interrupted_archive_transfers_identify_the_download_to_retry() {
    let path = "/example/ink/archive/v1.zip".to_owned();
    let server = fixtures::Releases::serve(
        BTreeMap::from([(path.clone(), b"partial".to_vec())]),
        Some(path.clone()),
    );
    let mut github = Github::new().unwrap();
    github.api = ReleaseApi::Override(server.url());
    github.web = server.url();
    let error = github
        .download("example/ink", Some("v1"), None, Target::LinuxX64)
        .err()
        .unwrap();
    assert!(error.contains(&path), "{error}");
    drop(server);
    let error = github
        .download("example/ink", None, None, Target::LinuxX64)
        .err()
        .unwrap();
    assert!(
        error.contains("/repos/example/ink/releases/latest"),
        "{error}"
    );
}

#[test]
fn package_manifests_and_checksum_files_must_be_utf8() {
    for (document, repo, rev) in [
        ("a source manifest", "example/ink", "v1"),
        ("a native checksum", "example/colour", "v1.2.3"),
    ] {
        let (_server, host) = release_host(fixtures::undecodable(document));
        let error = host
            .download(repo, Some(rev), None, Target::LinuxX64)
            .err()
            .unwrap();
        assert!(error.contains("utf-8"), "{document}: {error}");
    }
}

#[test]
fn report_client_setup_or_request_construction_failures_before_network_io() {
    use std::{env, process::Command};
    const MODE: &str = "NEOC_UNIT_CLIENT_FAILURE";
    if let Ok(mode) = env::var(MODE) {
        let error = if mode == "request" {
            Github::new()
                .unwrap()
                .download("example/ink", None, None, Target::LinuxX64)
                .err()
                .unwrap()
        } else {
            Github::new().err().unwrap()
        };
        assert!(error.contains("builder error"), "{error}");
        return;
    }
    for mode in [
        "request",
        #[cfg(target_os = "linux")]
        "client",
    ] {
        let exe = env::current_exe().unwrap();
        let mut child = Command::new(&exe);
        #[cfg(target_os = "linux")]
        if mode == "client" {
            child = Command::new("/bin/sh");
            child
                .args(["-c", fixtures::LIMIT_OPEN_FILES, "sh"])
                .arg(exe);
        }
        let output = child
            .args([
                "--exact",
                std::thread::current().name().unwrap(),
                "--nocapture",
            ])
            .env(MODE, mode)
            .env_remove("NEOC_GITHUB_API_URL")
            .env("GH_TOKEN", "fixture\nonly")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{mode}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn editor_dependencies_select_the_pinned_tree_for_both_release_and_development_scaffolds() {
    let development = fixtures::zip(&[
        ("README.md", "workspace root"),
        ("tooling/neoc-types/types/neoc/task.d.luau", "return {}"),
    ]);
    let released = fixtures::zip(&[("neoc/task.d.luau", "return {}")]);
    let (_server, host) = release_host(BTreeMap::from([
        ("/flying-dice/neoc/archive/abc123.zip".into(), development),
        ("/flying-dice/neoc/archive/types-v1.zip".into(), released),
    ]));
    for (rev, path) in [
        ("abc123", "tooling/neoc-types/types/neoc/task.d.luau"),
        ("types-v1", "neoc/task.d.luau"),
    ] {
        let package = host
            .download(
                "flying-dice/neoc",
                Some(rev),
                Some("neoc-types"),
                Target::LinuxX64,
            )
            .unwrap();
        assert_eq!(package.files.keys().collect::<Vec<_>>(), [path]);
    }
}
