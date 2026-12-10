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
    let module = objects::elf_with(
        0x3e,
        &["libc.so.6"],
        Some(neoc_abi::ABI),
        &["neoc_module_abi", "luaopen_colour"],
    );
    let archive = fixtures::native_archive("colour", triple, "so", module.clone());
    let checksum = neoc_package::ntar::sha256_hex(&archive);
    let (_server, host) = release_host(fixtures::native_routes(
        "colour", triple, archive, &checksum,
    ));
    let pkg = host
        .download("example/colour", Some("v1.2.3"), Some("drawing"), target)
        .unwrap();
    assert_eq!(pkg.name, "drawing");
    assert_eq!(pkg.entry, "/native/linux_x64/colour");
    assert_eq!(pkg.files["native/linux_x64/colour.so"], module);
    assert!(pkg.files.contains_key("types/colour.d.luau"));
    assert!(pkg.children.is_empty());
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
