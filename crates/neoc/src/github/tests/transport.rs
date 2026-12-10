use super::super::{self as publisher, Action, Github, ReleaseEvidence, TagState, Visibility};
use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use std::{env, fs, path::Path, process::Command};

/// Run the command adapter in a child so no other test observes these Git settings, PATH or cwd.
#[test]
fn github_transport_preserves_release_identity_across_failures_and_retries() {
    const CHILD: &str = "NEOC_PUBLISH_TRANSPORT_ROOT";
    if let Some(root) = env::var_os(CHILD) {
        let root = Path::new(&root);
        assert_eq!(
            env::current_dir().unwrap(),
            root.join("library").canonicalize().unwrap()
        );
        assert!(
            env::current_dir()
                .unwrap()
                .read_dir()
                .unwrap()
                .next()
                .is_none()
        );
        assert_eq!(env::var("GIT_ALLOW_PROTOCOL").as_deref(), Ok("file"));
        exercise_transport(root);
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    let tools = root.join("bin");
    let work = root.join("library");
    fs::create_dir(&tools).unwrap();
    fs::create_dir(&work).unwrap();
    let gh = tools.join("gh");
    fs::write(
        &gh,
        "#!/bin/sh\nexec python3 -I \"$NEOC_TEST_GH_SCRIPT\" gh \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    let old_paths = env::var_os("PATH").unwrap_or_default();
    let path = env::join_paths(std::iter::once(tools).chain(env::split_paths(&old_paths))).unwrap();
    let result = Command::new(env::current_exe().unwrap())
        .args(["--exact", "github::tests::transport::github_transport_preserves_release_identity_across_failures_and_retries", "--nocapture"])
        .current_dir(&work)
        .env(CHILD, root)
        .env("PATH", path)
        .env("AUTHOR_FIXTURE", root)
        .env("AUTHOR_RELEASE_TAG", "v0.1.0")
        .env("NEOC_TEST_GH_SCRIPT", Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/author_fixture.py"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", root.join("gitconfig"))
        .env("GIT_ALLOW_PROTOCOL", "file")
        .output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

const REPO: &str = "example/greeting";
const TAG: &str = "v0.1.0";

fn response(root: &Path, route: &str, body: &[u8], status: i32) {
    fs::write(
        root.join("api-response.json"),
        json!({"route":route, "body":body, "status":status}).to_string(),
    )
    .unwrap();
}

fn exercise_transport(root: &Path) {
    let git = |args: &[&str]| publisher::checked("git", args).unwrap();
    git(&["init", "-b", "main"]);
    git(&["config", "user.name", "Package author"]);
    git(&["config", "user.email", "author@example.invalid"]);
    git(&[
        "config",
        "--global",
        &format!("url.{}.insteadOf", root.join("github.git").display()),
        "https://github.com/example/greeting.git",
    ]);
    fs::write(
        "loom.config.luau",
        "return {package={name='greeting',version='0.1.0'}}",
    )
    .unwrap();
    fs::write("init.luau", "return {}").unwrap();
    git(&["add", "."]);
    git(&["commit", "-m", "Prepare package"]);
    let share = |create| {
        publisher::run(Github {
            action: Action::Share {
                repo: Some(REPO.into()),
                create,
            },
        })
    };
    assert!(share(None).unwrap_err().contains("repository unavailable"));
    assert!(publisher::api("repos/missing/project").unwrap().is_none());
    for (body, status, expected) in [
        (&b"not-json"[..], 0, "invalid JSON"),
        (&b""[..], 1, "repository access"),
    ] {
        response(root, "repos/example/greeting", body, status);
        assert!(
            share(Some(Visibility::Public))
                .unwrap_err()
                .contains(expected)
        );
    }
    fs::remove_file(root.join("api-response.json")).unwrap();
    share(Some(Visibility::Private)).unwrap();
    share(None).unwrap();

    let publish = || {
        publisher::run(Github {
            action: Action::Publish {
                version: "0.1.0".parse().unwrap(),
            },
        })
    };
    fs::write(root.join("draft"), TAG).unwrap();
    assert!(publish().unwrap_err().contains("draft"));
    fs::remove_file(root.join("draft")).unwrap();
    publish().unwrap();
    let release = fs::read(root.join("release.json")).unwrap();
    publish().unwrap();
    assert_eq!(fs::read(root.join("release.json")).unwrap(), release);
    assert!(publisher::command("neoc-nonexistent-github-test-program", &[]).is_err());
    assert!(
        publisher::checked("sh", &["-c", "printf '\\377'"])
            .unwrap_err()
            .contains("UTF-8")
    );
    let head = git(&["rev-parse", "HEAD"]);
    verify_workflow_states(root, &head);
    verify_asset_responses(root);
}

fn verify_workflow_states(root: &Path, head: &str) {
    let workflow = || publisher::native_workflow(REPO, head, TAG, TagState::Existing);
    assert!(matches!(workflow().unwrap(), ReleaseEvidence::WorkflowRun));
    fs::write(root.join("still-running"), "").unwrap();
    let state_route = format!("repos/{REPO}/actions/runs/12");
    response(root, &state_route, b"{}", 0);
    assert!(workflow().err().unwrap().contains("without a status"));
    response(
        root,
        &state_route,
        br#"{"status":"completed","conclusion":"success"}"#,
        0,
    );
    assert!(matches!(workflow().unwrap(), ReleaseEvidence::WorkflowRun));
    fs::remove_file(root.join("api-response.json")).unwrap();
    fs::remove_file(root.join("still-running")).unwrap();
    fs::write(root.join("failed-run"), "").unwrap();
    assert!(workflow().err().unwrap().contains("run 12 failed"));
    fs::remove_file(root.join("failed-run")).unwrap();
    fs::write(root.join("history-removed"), "").unwrap();
    assert!(matches!(
        workflow().unwrap(),
        ReleaseEvidence::PublishedAssets
    ));
    let route =
        format!("repos/{REPO}/actions/workflows/release.yml/runs?event=push&head_sha={head}");
    let run = json!({"head_sha":head,"head_branch":TAG,"event":"push"});
    response(
        root,
        &route,
        json!({"workflow_runs":[run]}).to_string().as_bytes(),
        0,
    );
    assert!(workflow().err().unwrap().contains("run ID"));
}

fn verify_asset_responses(root: &Path) {
    let route = format!("repos/{REPO}/releases/assets/27");
    let asset = |bytes: &[u8]| json!({"name":"sum","id":27,"size":bytes.len(),"digest":format!("sha256:{}", neoc_package::ntar::sha256_hex(bytes))});
    response(root, &route, b"original", 0);
    assert_eq!(
        publisher::asset_text(REPO, &asset(b"original"), 8).unwrap(),
        "original"
    );
    assert!(
        publisher::asset_text(REPO, &asset(b"original"), 7)
            .unwrap_err()
            .contains("size")
    );
    assert!(
        publisher::asset_text(REPO, &asset(b"replaced"), 8)
            .unwrap_err()
            .contains("verify")
    );
    assert!(
        publisher::asset_text(REPO, &json!({}), 8)
            .unwrap_err()
            .contains("ID")
    );
    response(root, &route, &[255], 0);
    assert!(
        publisher::asset_text(REPO, &asset(&[255]), 8)
            .unwrap_err()
            .contains("UTF-8")
    );
}
