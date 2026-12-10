use super::{Project, ReleaseEvidence, owner_repo, package, share, verify_native_release};
use serde_json::json;

#[test]
fn a_missing_or_different_destination_is_rejected_before_sharing() {
    let mut project = Project {
        branch: "refs/heads/main".into(),
        head: "abc".into(),
        origin: None,
    };
    assert!(
        share(&project, None, None)
            .unwrap_err()
            .contains("choose --repo")
    );
    project.origin = Some((
        "owner/tool".into(),
        "https://github.com/owner/tool.git".into(),
    ));
    assert!(
        share(&project, Some("owner/other"), None)
            .unwrap_err()
            .contains("differs from origin")
    );
    assert_eq!(owner_repo("Owner/tools.rs").unwrap(), "Owner/tools.rs");
    for invalid in ["owner", "owner/", "owner/tools/extra", "-owner/tools"] {
        assert!(owner_repo(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn published_versions_reject_build_metadata_before_reading_the_repository() {
    let version = "1.2.3+build.7".parse().unwrap();
    assert!(
        package("unavailable", &version)
            .err()
            .unwrap()
            .contains("build metadata")
    );
}

#[test]
fn publishing_requires_a_nonempty_uploaded_archive_and_checksum_for_every_target() {
    let version = "1.2.3-rc.1".parse().unwrap();
    let verify = |release: &serde_json::Value| {
        verify_native_release(
            "owner/colour",
            "head",
            release,
            "colour",
            &version,
            ReleaseEvidence::WorkflowRun,
        )
    };
    let mut assets = Vec::new();
    for target in [
        "x86_64-unknown-linux-gnu",
        "aarch64-unknown-linux-gnu",
        "aarch64-apple-darwin",
    ] {
        let archive = format!("neoc-colour-{version}-{target}.tar.gz");
        for name in [archive.clone(), format!("{archive}.sha256")] {
            assets.push(json!({"name":name,"state":"uploaded","size":30}));
        }
    }
    assert!(verify(&json!({"assets": assets})).is_ok());
    for (index, property, value) in [
        (0, "size", json!(0)),
        (3, "state", json!("new")),
        (5, "size", json!("30")),
    ] {
        let mut changed = assets.clone();
        changed[index][property] = value;
        let error = verify(&json!({"assets": changed})).unwrap_err();
        assert!(
            error.contains(assets[index]["name"].as_str().unwrap()),
            "{error}"
        );
    }
    assert!(
        verify(&json!({}))
            .unwrap_err()
            .contains("missing uploaded asset")
    );
}
