//! GitHub author commands. Only committed source is shared. The native workflow owns the release assets.
#[cfg(test)]
mod tests;

use std::process::{Command, Output};
use std::time::{Duration, Instant};

use clap::{Args, Subcommand, ValueEnum};
use serde::Deserialize;

#[derive(Debug, Args)]
pub struct Github {
    #[command(subcommand)]
    action: Action,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Visibility {
    Public,
    Private,
}

#[derive(Debug, Subcommand)]
enum Action {
    /// Push the project's clean, committed branch to a GitHub repository.
    Share {
        /// OWNER/REPO. Defaults to the GitHub origin.
        #[arg(long)]
        repo: Option<String>,
        /// Create a missing repository with this visibility. Named installation requires a public repository.
        #[arg(long)]
        create: Option<Visibility>,
    },
    /// Publish the manifest version at the shared commit. Native releases wait for the tag workflow.
    Publish {
        /// Package version, such as 0.1.0.
        version: semver::Version,
    },
}

// Git/gh may print a credential-bearing URL in their diagnostics. Report the operation and status only.
fn command(tool: &str, args: &[&str]) -> Result<Output, String> {
    Command::new(tool)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_HOST", "github.com")
        .output()
        .map_err(|e| format!("cannot start {tool}: {e}"))
}

fn checked(tool: &str, args: &[&str]) -> Result<String, String> {
    let out = command(tool, args)?;
    if !out.status.success() {
        return Err(format!(
            "{tool} {} failed ({}). Check repository access and authentication.",
            args[0], out.status
        ));
    }
    String::from_utf8(out.stdout)
        .map(|s| s.trim().to_owned())
        .map_err(|_| format!("{tool} returned invalid UTF-8"))
}

fn api(path: &str) -> Result<Option<serde_json::Value>, String> {
    let out = command("gh", &["api", "--hostname", "github.com", path])?;
    if out.status.success() {
        serde_json::from_slice(&out.stdout)
            .map(Some)
            .map_err(|_| "gh api returned invalid JSON".into())
    } else if String::from_utf8_lossy(&out.stderr).contains("HTTP 404") {
        Ok(None)
    } else {
        Err(format!(
            "gh api failed ({}). Check `gh auth status` and repository access.",
            out.status
        ))
    }
}

struct Project {
    branch: String,
    head: String,
    origin: Option<(String, String)>,
}

fn owner_repo(value: &str) -> Result<&str, String> {
    let valid = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && !s.starts_with(['.', '-'])
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    };
    if value
        .split_once('/')
        .is_some_and(|(owner, repo)| valid(owner) && valid(repo))
    {
        Ok(value)
    } else {
        Err("choose a GitHub repository as OWNER/REPO".into())
    }
}

fn project() -> Result<Project, String> {
    if !checked("git", &["rev-parse", "--show-prefix"])?.is_empty() {
        return Err("run this command at the package's Git repository root".into());
    }
    let branch = checked("git", &["symbolic-ref", "--quiet", "HEAD"])
        .map_err(|_| "check out the branch to share")?;
    if !branch.starts_with("refs/heads/") {
        return Err("check out the branch to share".into());
    }
    if !checked(
        "git",
        &["status", "--porcelain", "--untracked-files=normal"],
    )?
    .is_empty()
    {
        return Err("commit the files you intend to share and clean the working tree first".into());
    }
    let head = checked("git", &["rev-parse", "--verify", "HEAD^{commit}"])?;
    let origin = if checked("git", &["remote"])?
        .lines()
        .any(|name| name == "origin")
    {
        let url = checked("git", &["config", "--get", "remote.origin.url"])?;
        let path = [
            "https://github.com/",
            "git@github.com:",
            "ssh://git@github.com/",
        ]
        .iter()
        .find_map(|prefix| url.strip_prefix(prefix))
        .ok_or("origin must be a GitHub HTTPS or SSH repository without embedded credentials")?;
        let name = owner_repo(path.strip_suffix(".git").unwrap_or(path))?.to_owned();
        Some((name, url))
    } else {
        None
    };
    Ok(Project {
        branch,
        head,
        origin,
    })
}

fn share(
    project: &Project,
    selected: Option<&str>,
    create: Option<Visibility>,
) -> Result<(), String> {
    let existing = project.origin.as_ref();
    let repo = owner_repo(
        selected
            .or_else(|| existing.map(|(name, _)| name.as_str()))
            .ok_or("choose --repo OWNER/REPO")?,
    )?;
    if existing.is_some_and(|(name, _)| !name.eq_ignore_ascii_case(repo)) {
        return Err("the selected repository differs from origin".into());
    }
    if api(&format!("repos/{repo}"))?.is_none() {
        let visibility = match create.ok_or(
            "repository unavailable; choose --create public or --create private to create it",
        )? {
            Visibility::Private => "--private",
            Visibility::Public => "--public",
        };
        checked("gh", &["repo", "create", repo, visibility])?;
    }
    let default_url = format!("https://github.com/{repo}.git");
    let url = existing.map_or(default_url.as_str(), |(_, url)| url.as_str());
    // An explicit URL also prevents a configured origin.pushurl from changing the destination.
    checked(
        "git",
        &[
            "push",
            "--",
            url,
            &format!("{}:{}", project.head, project.branch),
        ],
    )?;
    if existing.is_none() {
        checked("git", &["remote", "add", "origin", url])?;
    }
    println!("Shared {} on {repo}", project.head);
    Ok(())
}

#[derive(Deserialize)]
struct CargoPackage {
    package: CargoVersion,
}

#[derive(Deserialize)]
struct CargoVersion {
    version: String,
}

#[derive(Deserialize)]
struct Kit {
    module: Module,
}

#[derive(Deserialize)]
struct Module {
    name: String,
}

fn tracked(head: &str, path: &str) -> Result<String, String> {
    // Reading the selected commit also excludes ignored, untracked and subsequently modified files.
    checked("git", &["show", &format!("{head}:{path}")])
        .map_err(|_| format!("commit {path} before publishing"))
}

enum Package {
    Luau,
    Native(String),
}

fn package(head: &str, version: &semver::Version) -> Result<Package, String> {
    if !version.build.is_empty() {
        return Err("release versions cannot include build metadata".into());
    }
    let (declared, package) = if let Ok(manifest) = tracked(head, "Cargo.toml") {
        let cargo: CargoPackage =
            toml::from_str(&manifest).map_err(|_| "Cargo.toml needs package.version")?;
        let kit: Kit = toml::from_str(&tracked(head, "bench/kit.toml")?)
            .map_err(|_| "bench/kit.toml needs module.name")?;
        tracked(head, "Cargo.lock")?;
        tracked(head, ".github/workflows/release.yml")?;
        tracked(head, &format!("types/{}.d.luau", kit.module.name))?;
        (cargo.package.version, Package::Native(kit.module.name))
    } else {
        let config =
            crate::manifest::evaluate(&tracked(head, "loom.config.luau")?, "loom.config.luau")?;
        let declared = config["package"]["version"]
            .as_str()
            .ok_or("loom.config.luau needs package.version")?;
        if !["init.luau", "init.lua", "src/init.luau", "src/init.lua"]
            .iter()
            .any(|path| tracked(head, path).is_ok())
        {
            return Err("commit an init.luau or init.lua at the package root or under src/".into());
        }
        (declared.to_owned(), Package::Luau)
    };
    if declared != version.to_string() {
        return Err(format!(
            "requested version {version} differs from manifest version {declared}"
        ));
    }
    Ok(package)
}

#[derive(Clone, Copy)]
enum TagState {
    Existing,
    NewlyPushed,
}

fn share_tag(project: &Project, url: &str, tag: &str) -> Result<TagState, String> {
    let tag_ref = format!("refs/tags/{tag}");
    let peeled = format!("{tag_ref}^{{}}");
    let refs = checked(
        "git",
        &["ls-remote", "--", url, &project.branch, &tag_ref, &peeled],
    )?;
    let refs: std::collections::HashMap<_, _> = refs
        .lines()
        .filter_map(|line| line.split_once('\t').map(|(sha, name)| (name, sha)))
        .collect();
    if let Some(previous) = refs
        .get(peeled.as_str())
        .or_else(|| refs.get(tag_ref.as_str()))
    {
        if *previous != project.head {
            return Err(format!("{tag} already identifies another commit"));
        }
        Ok(TagState::Existing)
    } else {
        if refs.get(project.branch.as_str()).copied() != Some(&project.head) {
            return Err("share this commit with `neoc github share` first".into());
        }
        checked(
            "git",
            &["push", "--", url, &format!("{}:{tag_ref}", project.head)],
        )?;
        Ok(TagState::NewlyPushed)
    }
}

#[derive(Clone, Copy)]
enum ReleaseEvidence {
    WorkflowRun,
    PublishedAssets,
}

fn native_workflow(
    repo: &str,
    head: &str,
    tag: &str,
    tag_state: TagState,
    discovery_timeout: Duration,
) -> Result<ReleaseEvidence, String> {
    let path =
        format!("repos/{repo}/actions/workflows/release.yml/runs?event=push&head_sha={head}");
    let started = Instant::now();
    loop {
        let runs = api(&path)?.unwrap_or_default();
        let run = runs["workflow_runs"].as_array().and_then(|runs| {
            runs.iter().find(|run| {
                run["head_sha"] == head && run["head_branch"] == tag && run["event"] == "push"
            })
        });
        if let Some(run) = run {
            let id = run["id"].as_u64().ok_or("release workflow has no run ID")?;
            let mut state = run.clone();
            if state["status"] != "completed" {
                println!("Waiting for release run {id} on {repo}");
            }
            while state["status"] != "completed" {
                std::thread::sleep(Duration::from_secs(3));
                state = api(&format!("repos/{repo}/actions/runs/{id}"))?
                    .ok_or("the release workflow run is unavailable")?;
                if state["status"].as_str().is_none() {
                    return Err("GitHub returned a release run without a status".into());
                }
            }
            if state["conclusion"] != "success" {
                refuse_draft(repo, tag)?;
                return Err(format!(
                    "release run {id} failed; inspect the run and retry it on GitHub"
                ));
            }
            return Ok(ReleaseEvidence::WorkflowRun);
        }
        if matches!(tag_state, TagState::Existing)
            && api(&format!("repos/{repo}/releases/tags/{tag}"))?.is_some()
        {
            return Ok(ReleaseEvidence::PublishedAssets);
        }
        if started.elapsed() >= discovery_timeout {
            return Err(format!(
                "no release.yml run found for {tag}; check GitHub Actions and retry"
            ));
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

const NATIVE_TARGETS: [&str; 3] = [
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "aarch64-apple-darwin",
];

fn uploaded<'a>(
    release: &'a serde_json::Value,
    file: &str,
) -> Result<&'a serde_json::Value, String> {
    release["assets"]
        .as_array()
        .and_then(|assets| {
            assets.iter().find(|asset| {
                asset["name"] == file
                    && asset["state"] == "uploaded"
                    && asset["size"].as_u64().is_some_and(|size| size > 0)
            })
        })
        .ok_or_else(|| format!("release is missing uploaded asset {file}"))
}

// Download a small text asset by its immutable asset ID. GitHub supplies the archive's digest
// directly, so checking three platforms never requires downloading their native binaries.
fn asset_text(repo: &str, asset: &serde_json::Value, limit: u64) -> Result<String, String> {
    let id = asset["id"].as_u64().ok_or("release asset has no ID")?;
    let size = asset["size"]
        .as_u64()
        .filter(|&n| n <= limit)
        .ok_or("invalid release asset size")?;
    let path = format!("repos/{repo}/releases/assets/{id}");
    let out = command(
        "gh",
        &[
            "api",
            "--hostname",
            "github.com",
            &path,
            "-H",
            "Accept: application/octet-stream",
        ],
    )?;
    let digest = format!("sha256:{}", neoc_package::ntar::sha256_hex(&out.stdout));
    if !out.status.success() || out.stdout.len() as u64 != size || asset["digest"] != digest {
        return Err(format!("could not verify release asset {}", asset["name"]));
    }
    String::from_utf8(out.stdout).map_err(|_| "invalid UTF-8 in release asset".into())
}

fn verify_native_release(
    repo: &str,
    head: &str,
    release: &serde_json::Value,
    name: &str,
    version: &semver::Version,
    evidence: ReleaseEvidence,
    read_asset: impl Fn(&serde_json::Value, u64) -> Result<String, String>,
) -> Result<(), String> {
    let mut packages = Vec::new();
    // The v0.3.x workflow's release contract also listed Intel macOS. Check both assets when
    // either is present so an intact older release can be retried and a partial pair is refused.
    let assets = release["assets"].as_array().map_or(&[][..], Vec::as_slice);
    let intel = "x86_64-apple-darwin";
    let intel_archive = format!("neoc-{name}-{version}-{intel}.tar.gz");
    let intel_sum = format!("{intel_archive}.sha256");
    let has_intel = assets
        .iter()
        .any(|a| a["name"] == intel_archive || a["name"] == intel_sum);
    for target in NATIVE_TARGETS.into_iter().chain(has_intel.then_some(intel)) {
        let archive = format!("neoc-{name}-{version}-{target}.tar.gz");
        let checksum = format!("{archive}.sha256");
        let binary = uploaded(release, &archive)?;
        let sum = uploaded(release, &checksum)?;
        let text = read_asset(sum, 1024)?;
        let (hash, file) = text
            .trim_end()
            .split_once("  ")
            .ok_or("invalid release checksum line")?;
        if file != archive
            || hash.len() != 64
            || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            || binary["digest"] != format!("sha256:{hash}")
        {
            return Err(format!("release checksum does not match {archive}"));
        }
        packages
            .push(serde_json::json!({"target": target, "archive": archive, "checksum": checksum}));
    }
    // Older release workflows shipped only archive/checksum pairs. They need a retained successful run.
    let health_name = "neoc-health-v1.json";
    let carries_health = assets.iter().any(|asset| asset["name"] == health_name);
    if carries_health || matches!(evidence, ReleaseEvidence::PublishedAssets) {
        let asset = uploaded(release, health_name)?;
        if asset["content_type"] != "application/json" {
            return Err("the release health record must be an application/json asset".into());
        }
        let text = read_asset(asset, 1 << 20)?;
        let health: serde_json::Value =
            serde_json::from_str(&text).map_err(|_| "invalid release health record")?;
        let matches = health["packages"].as_array().is_some_and(|entries| {
            entries.len() == packages.len()
                && packages.iter().all(|package| entries.contains(package))
        });
        let sdk = health["neoc"]
            .as_str()
            .and_then(|v| semver::Version::parse(v).ok());
        let abi = health["abi"].as_str().unwrap_or_default();
        if sdk.is_none_or(|v| !v.build.is_empty())
            || abi.trim().is_empty()
            || abi.len() > 200
            || !abi.bytes().all(|b| (b' '..=b'~').contains(&b))
        {
            return Err(
                "release health record needs the published neoc version and a printable native ABI"
                    .into(),
            );
        }
        if health["schema"] != 1
            || !health["repository"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(repo))
            || health["version"] != format!("v{version}")
            || health["commit"] != head
            || !matches
            || health["release_run_id"].as_u64().unwrap_or(0) == 0
            || health["release_run_attempt"].as_u64().unwrap_or(0) == 0
        {
            return Err(
                "release health record does not identify this commit, tag and packages".into(),
            );
        }
    }
    Ok(())
}

fn refuse_draft(repo: &str, tag: &str) -> Result<(), String> {
    let drafts = checked(
        "gh",
        &[
            "api",
            "--hostname",
            "github.com",
            &format!("repos/{repo}/releases?per_page=100"),
            "--paginate",
            "--jq",
            ".[] | select(.draft) | .tag_name",
        ],
    )?;
    if drafts.lines().any(|name| name == tag) {
        return Err(draft_message(tag));
    }
    Ok(())
}

fn draft_message(tag: &str) -> String {
    format!(
        "inspect the existing draft for {tag} on GitHub; verify its commit and assets, or choose another version"
    )
}

fn check_published(release: &serde_json::Value, tag: &str, prerelease: bool) -> Result<(), String> {
    if release["draft"] == true {
        return Err(draft_message(tag));
    }
    if release["tag_name"] != tag || release["draft"] != false {
        return Err(format!("the release of {tag} has not been published"));
    }
    if release["prerelease"] != prerelease {
        return Err(format!(
            "the existing release's prerelease setting disagrees with {tag}; inspect it on GitHub"
        ));
    }
    Ok(())
}

/// These released revisions of the official native publisher always create a stable release,
/// including when the module version is a prerelease. Reusable workflows can be pinned by tag or SHA.
fn check_prerelease_workflow(text: &str) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Workflow {
        jobs: std::collections::BTreeMap<String, Job>,
    }
    #[derive(Deserialize)]
    struct Job {
        uses: Option<String>,
    }
    let workflow: Workflow = serde_saphyr::from_str(text)
        .map_err(|e| format!("could not read jobs in .github/workflows/release.yml: {e}"))?;
    for called in workflow.jobs.values().filter_map(|job| job.uses.as_deref()) {
        let Some((path, pin)) = called.split_once('@') else {
            continue;
        };
        let Some((repo, file)) = path.split_once("/.github/workflows/") else {
            continue;
        };
        if !repo.eq_ignore_ascii_case("flying-dice/neoc") || file != "native-module-release.yml" {
            continue;
        }
        let old_tag = pin
            .strip_prefix('v')
            .and_then(|v| semver::Version::parse(v).ok())
            .is_some_and(|version| version <= semver::Version::new(0, 3, 3));
        let old_commit = matches!(
            pin,
            "9d6310380b2e803d9702660e4067aa0ce5fe9e76"
                | "339b1a2b1f1ca09799116871e52fe4682b749ca3"
                | "728e9b22f6daee5bc7d31bb6bd11f04f42882e06"
                | "60458dc40d7d7469210383cd7d318b45f1cd4f32"
                | "907b9606755a40cc1fb6bf916aaf6c848eeb8ac5"
        );
        if old_tag || old_commit {
            return Err(format!(
                "update the native release workflow and matching SDK before publishing a prerelease: {called} creates stable releases"
            ));
        }
    }
    Ok(())
}

fn publish(project: &Project, version: &semver::Version) -> Result<(), String> {
    let package = package(&project.head, version)?;
    let (repo, url) = project
        .origin
        .as_ref()
        .ok_or("share the package to GitHub first")?;
    let tag = format!("v{version}");
    let path = format!("repos/{repo}/releases/tags/{tag}");
    let existing = api(&path)?;
    let prerelease = !version.pre.is_empty();
    if let Some(release) = &existing {
        check_published(release, &tag, prerelease)?;
    } else {
        // A draft may name an uncreated tag. Pushing it would run the author's workflows.
        refuse_draft(repo, &tag)?;
        if prerelease && matches!(package, Package::Native(_)) {
            check_prerelease_workflow(&tracked(&project.head, ".github/workflows/release.yml")?)?;
        }
    }
    let tag_state = share_tag(project, url, &tag)?;
    let native = if let Package::Native(name) = &package {
        Some((
            name,
            native_workflow(
                repo,
                &project.head,
                &tag,
                tag_state,
                Duration::from_secs(90),
            )?,
        ))
    } else {
        None
    };
    if native.is_none() && existing.is_none() {
        let notes = format!("Package release {tag}");
        let mut args = vec![
            "release",
            "create",
            &tag,
            "--repo",
            repo,
            "--verify-tag",
            "--title",
            &tag,
            "--notes",
            &notes,
        ];
        if prerelease {
            args.push("--prerelease");
        }
        checked("gh", &args)?;
    }
    let release = api(&path)?.ok_or("the tagged GitHub Release is missing")?;
    check_published(&release, &tag, prerelease)?;
    if let Some((name, evidence)) = native {
        verify_native_release(
            repo,
            &project.head,
            &release,
            name,
            version,
            evidence,
            |asset, limit| asset_text(repo, asset, limit),
        )?;
    }
    println!("Published {repo}@{tag}");
    Ok(())
}

pub fn run(args: Github) -> Result<(), String> {
    let project = project()?;
    match args.action {
        Action::Share { repo, create } => share(&project, repo.as_deref(), create),
        Action::Publish { version } => publish(&project, &version),
    }
}
