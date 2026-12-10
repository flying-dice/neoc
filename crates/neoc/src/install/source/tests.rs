use super::{Asset, Github, Source, project_dependencies, requested};
use neoc_package::ntar::Target;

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
