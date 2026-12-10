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
        "#!/bin/sh\nif test -f \"$AUTHOR_FIXTURE/tag\"; then read -r AUTHOR_RELEASE_TAG < \"$AUTHOR_FIXTURE/tag\"; export AUTHOR_RELEASE_TAG; fi\nexec python3 -I \"$NEOC_TEST_GH_SCRIPT\" gh \"$@\"\n",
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
    // A repository inaccessible to this account cannot be re-created by the share command.
    fs::write(root.join("github.git"), "").unwrap();
    assert!(
        share(Some(Visibility::Private))
            .unwrap_err()
            .contains("gh repo failed")
    );
    fs::remove_file(root.join("github.git")).unwrap();
    share(Some(Visibility::Public)).unwrap();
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
    fs::remove_file(root.join("api-response.json")).unwrap();
    verify_prerelease_publication(root);
}

fn verify_workflow_states(root: &Path, head: &str) {
    let workflow = || {
        publisher::native_workflow(
            REPO,
            head,
            TAG,
            TagState::Existing,
            std::time::Duration::from_secs(1),
        )
    };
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
    let error = publisher::native_workflow(
        REPO,
        head,
        TAG,
        TagState::NewlyPushed,
        std::time::Duration::from_secs(1),
    )
    .err()
    .unwrap();
    assert!(
        error.contains("no release.yml run found for v0.1.0"),
        "{error}"
    );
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

fn verify_prerelease_publication(root: &Path) {
    let git = |args: &[&str]| publisher::checked("git", args).unwrap();
    let version = "0.2.0-beta.1";
    let tag = format!("v{version}");
    fs::write(root.join("tag"), format!("{tag}\n")).unwrap();
    fs::remove_file(root.join("history-removed")).unwrap();
    fs::write(
        "loom.config.luau",
        format!("return {{package={{name='greeting',version='{version}'}}}}"),
    )
    .unwrap();
    git(&["commit", "-am", "Prepare Luau prerelease"]);
    let share = || {
        publisher::run(Github {
            action: Action::Share {
                repo: None,
                create: None,
            },
        })
        .unwrap();
    };
    let publish = |v: &str| {
        publisher::run(Github {
            action: Action::Publish {
                version: v.parse().unwrap(),
            },
        })
    };
    share();
    assert!(publish("0.3.0").unwrap_err().contains("manifest version"));
    publish(version).unwrap();
    let path = root.join(format!("{tag}.json"));
    let luau: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(luau["prerelease"], true);

    let version = "0.3.0-beta.1";
    let tag = format!("v{version}");
    fs::write(root.join("tag"), format!("{tag}\n")).unwrap();
    fs::create_dir_all("bench").unwrap();
    fs::create_dir_all("types").unwrap();
    fs::create_dir_all(".github/workflows").unwrap();
    fs::write("Cargo.toml", format!("[package]\nversion='{version}'")).unwrap();
    fs::write("Cargo.lock", "version = 4").unwrap();
    fs::write("bench/kit.toml", "[module]").unwrap();
    fs::write("types/greeting.d.luau", "return {}").unwrap();
    fs::write(".github/workflows/release.yml", "jobs: [unfinished").unwrap();
    git(&["add", "."]);
    git(&["commit", "-m", "Prepare incomplete native metadata"]);
    assert!(publish(version).unwrap_err().contains("module.name"));
    fs::write("bench/kit.toml", "[module]\nname='greeting'").unwrap();
    git(&["commit", "-am", "Add module name"]);
    assert!(
        publish(version)
            .unwrap_err()
            .contains("could not read jobs")
    );
    let old = "jobs:\n  release:\n    uses: flying-dice/neoc/.github/workflows/native-module-release.yml@v0.3.3";
    fs::write(".github/workflows/release.yml", old).unwrap();
    git(&["commit", "-am", "Use the stable-only workflow"]);
    assert!(
        publish(version)
            .unwrap_err()
            .contains("update the native release workflow")
    );
    fs::write(
        ".github/workflows/release.yml",
        old.replace("v0.3.3", "v0.4.0"),
    )
    .unwrap();
    git(&["commit", "-am", "Update the native workflow"]);
    share();

    // Verify a retained legacy release from uploaded checksum bodies without rebuilding a library.
    let head = git(&["rev-parse", "HEAD"]);
    git(&["push", "origin", &format!("{head}:refs/tags/{tag}")]);
    let assets = legacy_assets(root, version);
    let path = root.join(format!("{tag}.json"));
    let mut release = json!({"tag_name":tag,"draft":false,"prerelease":true,"assets":assets});
    fs::write(&path, release.to_string()).unwrap();
    publish(version).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), release.to_string());
    release["assets"][0]["digest"] = json!("sha256:changed");
    fs::write(&path, release.to_string()).unwrap();
    assert!(
        publish(version)
            .unwrap_err()
            .contains("checksum does not match")
    );
    release["assets"][0] = assets[0].clone();
    release["assets"].as_array_mut().unwrap().push(json!({"name":"neoc-health-v1.json","size":1,"state":"uploaded","content_type":"text/plain"}));
    fs::write(&path, release.to_string()).unwrap();
    assert!(publish(version).unwrap_err().contains("application/json"));
    assert_eq!(fs::read_to_string(path).unwrap(), release.to_string());
    let tag_ref = format!("refs/tags/{tag}");
    assert_eq!(
        git(&["ls-remote", "origin", &tag_ref]),
        format!("{head}\t{tag_ref}")
    );
}

fn legacy_assets(root: &Path, version: &str) -> Vec<serde_json::Value> {
    let dist = root.join("runner/dist");
    fs::create_dir_all(&dist).unwrap();
    let mut assets = Vec::new();
    for target in publisher::NATIVE_TARGETS {
        let archive = format!("neoc-greeting-{version}-{target}.tar.gz");
        let hash = neoc_package::ntar::sha256_hex(target.as_bytes());
        let checksum = format!("{hash}  {archive}\n");
        for (name, bytes) in [
            (archive.clone(), target.as_bytes()),
            (format!("{archive}.sha256"), checksum.as_bytes()),
        ] {
            fs::write(dist.join(&name), bytes).unwrap();
            assets.push(json!({
                "name":name, "state":"uploaded", "id":assets.len()+1, "size":bytes.len(),
                "digest":format!("sha256:{}",neoc_package::ntar::sha256_hex(bytes)),
            }));
        }
    }
    assets
}
