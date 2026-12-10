use super::{
    NATIVE_TARGETS, Project, ReleaseEvidence, owner_repo, package, share, verify_native_release,
};
use serde_json::json;
use std::{env, fs, process::Command};

#[cfg(unix)]
mod transport;

#[test]
fn only_an_old_official_native_publisher_blocks_a_new_prerelease_tag() {
    let caller = "flying-dice/neoc/.github/workflows/native-module-release.yml";
    for (workflow, allowed) in [
        ("./.github/workflows/check.yml".into(), true),
        ("actions/checkout@v4".into(), true),
        (format!("{caller}@v0.3.3"), false),
        (format!("{caller}@v0.2.0"), false),
        (
            format!("{caller}@907b9606755a40cc1fb6bf916aaf6c848eeb8ac5"),
            false,
        ),
        (format!("{caller}@v0.4.0"), true),
        (
            format!("{caller}@3744090724425767088055948e449e6ecab194ea"),
            true,
        ),
        (
            "owner/custom/.github/workflows/native-module-release.yml@v0.3.3".into(),
            true,
        ),
    ] {
        let yaml = format!(
            "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps: []\n  publish:\n    uses: '{workflow}'\n"
        );
        assert_eq!(
            super::check_prerelease_workflow(&yaml).is_ok(),
            allowed,
            "{workflow}"
        );
    }
}

#[test]
fn committed_package_contents_and_remote_tags_are_checked_in_a_git_repository() {
    // Git's current repository is process-global. Run these internals in a child of the unit
    // test binary so concurrently running tests keep their own working directory and environment.
    const CHILD: &str = "NEOC_UNIT_PUBLISH_GIT_ROOT";
    if env::var_os(CHILD).is_none() {
        let scratch = tempfile::tempdir().unwrap();
        let work = scratch.path().join("library");
        fs::create_dir(&work).unwrap();
        let result = Command::new(env::current_exe().unwrap())
            .arg("--exact")
            .arg("github::tests::committed_package_contents_and_remote_tags_are_checked_in_a_git_repository")
            .arg("--nocapture")
            .current_dir(&work)
            .env(CHILD, &work)
            .env("GIT_CONFIG_NOSYSTEM","1")
            .env("GIT_CONFIG_GLOBAL",scratch.path().join("gitconfig"))
            .env("GIT_ALLOW_PROTOCOL", "file")
            .output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    let work = fs::canonicalize(env::var_os(CHILD).unwrap()).unwrap();
    assert_eq!(fs::canonicalize(".").unwrap(), work);
    assert!(work.read_dir().unwrap().next().is_none());
    assert!(!work.parent().unwrap().join("remote.git").exists());
    check_repository_contents_and_tags();
}

fn check_repository_contents_and_tags() {
    let git = |args: &[&str]| super::checked("git", args).unwrap();
    let version = "1.0.0".parse().unwrap();
    git(&["init", "-b", "main"]);
    git(&["config", "user.name", "Unit test"]);
    git(&["config", "user.email", "unit@example.invalid"]);
    fs::write(
        "loom.config.luau",
        "return {package={name='greeting', version='1.0.0'}}",
    )
    .unwrap();
    git(&["add", "--", "loom.config.luau"]);
    git(&["commit", "-m", "Record manifest"]);
    let project = super::project().unwrap();
    assert!(project.origin.is_none());
    verify_publisher_requires_a_branch_at_the_root();
    assert!(
        package(&project.head, &version)
            .err()
            .unwrap()
            .contains("init.luau")
    );
    fs::write("init.luau", "return {}").unwrap();
    assert!(super::project().err().unwrap().contains("clean"));
    git(&["add", "--", "init.luau"]);
    git(&["commit", "-m", "Add library"]);
    git(&[
        "remote",
        "add",
        "origin",
        "git@github.com:example/greeting.git",
    ]);
    let shared = super::project().unwrap();
    assert_eq!(shared.origin.as_ref().unwrap().0, "example/greeting");
    assert!(matches!(
        package(&shared.head, &version).unwrap(),
        super::Package::Luau
    ));
    git(&["init", "--bare", "../remote.git"]);
    assert!(
        super::share_tag(&shared, "../remote.git", "v1.0.0")
            .err()
            .unwrap()
            .contains("share this commit")
    );
    git(&["push", "../remote.git", "main"]);
    // A lightweight tag and an annotated tag both identify the same immutable commit.
    assert!(matches!(
        super::share_tag(&shared, "../remote.git", "v1.0.0").unwrap(),
        super::TagState::NewlyPushed
    ));
    git(&["tag", "-a", "v1.0.0-rc.1", "-m", "Release candidate"]);
    git(&["push", "../remote.git", "refs/tags/v1.0.0-rc.1"]);
    for tag in ["v1.0.0", "v1.0.0-rc.1"] {
        assert!(matches!(
            super::share_tag(&shared, "../remote.git", tag).unwrap(),
            super::TagState::Existing
        ));
    }
    fs::write("Cargo.toml", "[package]\nversion='1.0.0'\n").unwrap();
    git(&["add", "--", "Cargo.toml"]);
    git(&["commit", "-m", "Start native package"]);
    let native = super::project().unwrap();
    assert!(
        package(&native.head, &version)
            .err()
            .unwrap()
            .contains("bench/kit.toml")
    );
    assert!(
        super::share_tag(&native, "../remote.git", "v1.0.0")
            .err()
            .unwrap()
            .contains("another commit")
    );
    git(&[
        "remote",
        "set-url",
        "origin",
        "https://example.invalid/greeting",
    ]);
    assert!(
        super::project()
            .err()
            .unwrap()
            .contains("GitHub HTTPS or SSH")
    );
    git(&["switch", "--detach"]);
    assert!(
        super::project()
            .err()
            .unwrap()
            .contains("check out the branch")
    );
}

fn verify_publisher_requires_a_branch_at_the_root() {
    fs::create_dir("src").unwrap();
    env::set_current_dir("src").unwrap();
    assert!(super::project().err().unwrap().contains("repository root"));
    env::set_current_dir("..").unwrap();
    let git = |args: &[&str]| super::checked("git", args).unwrap();
    git(&["update-ref", "refs/reviews/current", "HEAD"]);
    git(&["symbolic-ref", "HEAD", "refs/reviews/current"]);
    assert!(
        super::project()
            .err()
            .unwrap()
            .contains("check out the branch")
    );
    git(&["symbolic-ref", "HEAD", "refs/heads/main"]);
}

#[test]
fn publication_requires_the_matching_published_tag_and_prerelease_status() {
    let tag = "v0.2.0-beta.1";
    let published = json!({"tag_name": tag, "draft": false, "prerelease": true});
    super::check_published(&published, tag, true).unwrap();
    assert!(
        super::check_published(&published, tag, false)
            .unwrap_err()
            .contains("prerelease")
    );
    for (field, value, message) in [
        ("draft", json!(true), "draft"),
        ("draft", json!(null), "published"),
        ("tag_name", json!("v0.2.0"), "published"),
        ("prerelease", json!(false), "prerelease"),
    ] {
        let mut changed = published.clone();
        changed[field] = value;
        assert!(
            super::check_published(&changed, tag, true)
                .unwrap_err()
                .contains(message)
        );
    }
}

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
    assert!(
        share(&project, Some("owner/"), None)
            .unwrap_err()
            .contains("OWNER/REPO")
    );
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
    let hash = "ab".repeat(32);
    let verify = |release: &serde_json::Value| {
        verify_native_release(
            "owner/colour",
            "head",
            release,
            "colour",
            &version,
            ReleaseEvidence::WorkflowRun,
            |asset, _| {
                Ok(format!(
                    "{hash}  {}\n",
                    asset["name"].as_str().unwrap().trim_end_matches(".sha256")
                ))
            },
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
            assets.push(
                json!({"name":name,"state":"uploaded","size":30,"digest":format!("sha256:{hash}")}),
            );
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

#[test]
fn every_available_health_record_must_identify_the_actual_release() {
    let version = "1.2.3".parse().unwrap();
    let head = "ab".repeat(20);
    let hash = "cd".repeat(32);
    let mut packages = Vec::new();
    let mut assets = Vec::new();
    // The released 0.3.3 workflow also included the Intel macOS pair in its health record.
    for target in NATIVE_TARGETS.into_iter().chain(["x86_64-apple-darwin"]) {
        let archive = format!("neoc-colour-{version}-{target}.tar.gz");
        let checksum = format!("{archive}.sha256");
        packages.push(json!({"archive":archive,"target":target,"checksum":checksum}));
        for name in [archive, checksum] {
            assets.push(
                json!({"name":name,"size":40,"state":"uploaded","digest":format!("sha256:{hash}")}),
            );
        }
    }
    assets.push(json!({"name":"neoc-health-v1.json","size":40,"state":"uploaded","content_type":"application/json"}));
    let release = json!({"assets":assets});
    let health = json!({"schema":1,"repository":"OWNER/colour","version":"v1.2.3","commit":head,
                        "neoc":"0.2.1","abi":"neoc-module/1 luau/700 mlua/0.11.0",
                        "release_run_id":14,"release_run_attempt":2,"packages":packages});
    let verify = |release: &serde_json::Value, evidence, health: &serde_json::Value| {
        verify_native_release(
            "owner/colour",
            &head,
            release,
            "colour",
            &version,
            evidence,
            |asset, _| {
                let name = asset["name"].as_str().unwrap();
                Ok(if let Some(archive) = name.strip_suffix(".sha256") {
                    format!("{hash}  {archive}\n")
                } else {
                    health.to_string()
                })
            },
        )
    };
    for evidence in [
        ReleaseEvidence::WorkflowRun,
        ReleaseEvidence::PublishedAssets,
    ] {
        verify(&release, evidence, &health).unwrap();
        for (field, value) in [
            ("schema", json!(2)),
            ("repository", json!("another/colour")),
            ("version", json!("v1.2.4")),
            ("commit", json!("another commit")),
            ("neoc", json!(null)),
            ("neoc", json!("unknown")),
            ("neoc", json!("0.2.1+build")),
            ("abi", json!(null)),
            ("abi", json!("")),
            ("abi", json!("bad\nabi")),
            ("abi", json!("a".repeat(201))),
            ("release_run_id", json!(0)),
            ("release_run_attempt", json!(null)),
            ("packages", json!([packages[0], packages[0], packages[1]])),
        ] {
            let mut wrong = health.clone();
            wrong[field] = value;
            assert!(
                verify(&release, evidence, &wrong)
                    .unwrap_err()
                    .contains("health record"),
                "{field}"
            );
        }
    }
    let mut legacy = release.clone();
    let mut record = legacy["assets"].as_array_mut().unwrap().pop().unwrap();
    verify(&legacy, ReleaseEvidence::WorkflowRun, &health).unwrap();
    assert!(
        verify(&legacy, ReleaseEvidence::PublishedAssets, &health)
            .unwrap_err()
            .contains("neoc-health-v1.json")
    );
    // A fourth platform was optional. Once advertised, its digest is as binding as the other three.
    let mut bad_intel = legacy.clone();
    bad_intel["assets"][6]["digest"] = json!("sha256:changed");
    assert!(
        verify(&bad_intel, ReleaseEvidence::WorkflowRun, &health)
            .unwrap_err()
            .contains("x86_64-apple-darwin")
    );
    record["content_type"] = json!("text/plain");
    legacy["assets"].as_array_mut().unwrap().push(record);
    assert!(
        verify(&legacy, ReleaseEvidence::WorkflowRun, &health)
            .unwrap_err()
            .contains("application/json")
    );
}
