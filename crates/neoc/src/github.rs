//! GitHub author commands. Only committed source is shared. The native workflow owns the release assets.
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
    let branch = checked("git", &["symbolic-ref", "HEAD"])?;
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

fn share_tag(project: &Project, url: &str, tag: &str) -> Result<(), String> {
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
    } else {
        if refs.get(project.branch.as_str()).copied() != Some(&project.head) {
            return Err("share this commit with `neoc github share` first".into());
        }
        checked(
            "git",
            &["push", "--", url, &format!("{}:{tag_ref}", project.head)],
        )?;
    }
    Ok(())
}

fn native_workflow(repo: &str, head: &str, tag: &str) -> Result<(), String> {
    let path =
        format!("repos/{repo}/actions/workflows/release.yml/runs?event=push&head_sha={head}");
    let started = Instant::now();
    loop {
        let runs = api(&path)?.ok_or("release.yml is unavailable on GitHub")?;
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
            return Ok(());
        }
        if started.elapsed() >= Duration::from_secs(90) {
            return Err(format!(
                "no release.yml run found for {tag}; check GitHub Actions and retry"
            ));
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

fn native_assets(
    release: &serde_json::Value,
    name: &str,
    version: &semver::Version,
) -> Result<(), String> {
    let assets = release["assets"]
        .as_array()
        .ok_or("release has no assets")?;
    for target in [
        "x86_64-unknown-linux-gnu",
        "aarch64-unknown-linux-gnu",
        "aarch64-apple-darwin",
    ] {
        let archive = format!("neoc-{name}-{version}-{target}.tar.gz");
        for file in [&archive, &format!("{archive}.sha256")] {
            if !assets.iter().any(|asset| {
                asset["name"] == *file
                    && asset["state"] == "uploaded"
                    && asset["size"].as_u64().is_some_and(|size| size > 0)
            }) {
                return Err(format!("release is missing uploaded asset {file}"));
            }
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

fn publish(project: &Project, version: &semver::Version) -> Result<(), String> {
    let package = package(&project.head, version)?;
    let (repo, url) = project
        .origin
        .as_ref()
        .ok_or("share the package to GitHub first")?;
    let tag = format!("v{version}");
    share_tag(project, url, &tag)?;
    let path = format!("repos/{repo}/releases/tags/{tag}");
    if let Package::Native(_) = &package {
        native_workflow(repo, &project.head, &tag)?;
    } else if api(&path)?.is_none() {
        refuse_draft(repo, &tag)?;
        checked(
            "gh",
            &[
                "release",
                "create",
                &tag,
                "--repo",
                repo,
                "--verify-tag",
                "--title",
                &tag,
                "--notes",
                &format!("Package release {tag}"),
            ],
        )?;
    }
    let release = api(&path)?.ok_or("the tagged GitHub Release is missing")?;
    if release["draft"] == true {
        return Err(draft_message(&tag));
    }
    if release["tag_name"] != tag || release["draft"] != false {
        return Err(format!("the release of {tag} has not been published"));
    }
    if let Package::Native(name) = &package {
        native_assets(&release, name, version)?;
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
