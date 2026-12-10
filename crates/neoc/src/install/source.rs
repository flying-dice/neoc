//! GitHub's tagged source archives and the native-module-release asset contract.
#[cfg(test)]
mod auth_tests;

use super::{Files, component};
use crate::manifest;
use neoc_package::ntar::sha256_hex;
use neoc_package::{
    MAX_ARCHIVE, Package,
    ntar::{Target, looks_native, native_problem},
};
use reqwest::{
    StatusCode, Url,
    blocking::{Client, RequestBuilder, Response},
};
use serde::Deserialize;
use std::{collections::BTreeMap, io::Read, time::Duration};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Source {
    pub repo: String,
    pub rev: String,
}

impl Source {
    // GitHub repository names are case-insensitive. Loom package names and pinned refs are literal.
    pub(super) fn package_key(&self, name: &str) -> (String, String, String) {
        (
            self.repo.to_ascii_lowercase(),
            self.rev.clone(),
            name.to_owned(),
        )
    }
}

pub(super) fn repository_from_url(url: &str) -> Option<&str> {
    let repo = url
        .strip_prefix("https://github.com/")?
        .trim_end_matches('/');
    Some(repo.strip_suffix(".git").unwrap_or(repo))
}

fn repository(value: &str) -> Result<String, String> {
    let (owner, repo) = value
        .split_once('/')
        .ok_or_else(|| format!("unknown package '{value}': use owner/repository[@version]"))?;
    component(owner)?;
    component(repo)?;
    Ok(value.to_owned())
}

pub(super) fn requested(name: &str) -> Result<(String, Option<String>), String> {
    let (name, version) = name
        .split_once('@')
        .map_or((name, None), |(n, v)| (n, Some(v)));
    let (repo, default) = match name.to_ascii_lowercase().as_str() {
        "flipbookbatteries" => ("flipbook-labs/flipbook-batteries", Some("v0.9.0")),
        "hyper" => ("flying-dice/neoc-vnd-hyper", Some("v0.1.1")),
        _ => (name, None),
    };
    let rev = version
        .or(default)
        .map(|v| {
            component(v)?;
            // Only the command line accepts an unprefixed semantic version. Loom revisions are always literal.
            let core = v.split_once('-').map_or(v, |(core, _)| core);
            let semver = core.split('.').count() == 3
                && core
                    .split('.')
                    .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
            Ok::<_, String>(if semver {
                format!("v{v}")
            } else {
                v.to_owned()
            })
        })
        .transpose()?;
    Ok((repository(repo)?, rev))
}

#[derive(Deserialize)]
struct Dependency {
    rev: String,
    source: String,
    #[serde(rename = "sourceKind")]
    kind: String,
    name: Option<String>,
}

pub(super) struct Child {
    pub alias: String,
    pub name: String,
    pub source: Source,
}

pub(super) struct Download {
    pub name: String,
    pub source: Source,
    pub files: Files,
    pub entry: String,
    pub children: Vec<Child>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
}

/// Only requests built from the fixed public API base can carry an API credential.
enum ReleaseApi {
    Github(Option<String>),
    Override(String),
}

impl ReleaseApi {
    fn from_env(read: impl Fn(&str) -> Option<String>) -> Self {
        if let Some(base) = read("NEOC_GITHUB_API_URL") {
            return Self::Override(base);
        }
        let token = ["GH_TOKEN", "GITHUB_TOKEN"]
            .iter()
            .filter_map(|key| read(key))
            .find(|value| !value.trim().is_empty());
        Self::Github(token)
    }

    fn release(&self, client: &Client, repo: &str, selection: &str) -> RequestBuilder {
        let (base, token) = match self {
            Self::Github(token) => ("https://api.github.com", token.as_ref()),
            Self::Override(base) => (base.as_str(), None),
        };
        let request = client.get(format!("{base}/repos/{repo}/releases/{selection}"));
        // Request-scoped authorization. reqwest removes it when a redirect changes scheme, host or port.
        match token {
            Some(token) => request.bearer_auth(token),
            None => request,
        }
    }
}

pub(super) struct Github {
    client: Client,
    api: ReleaseApi,
    web: String,
}

struct DownloadResponse {
    url: Url,
    response: Response,
}

impl DownloadResponse {
    fn bytes(self, limit: usize) -> Result<Vec<u8>, String> {
        let Self { url, response } = self;
        let response = response
            .error_for_status()
            .map_err(|e| format!("{url}: {e}"))?;
        let mut bytes = Vec::new();
        response
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("{url}: {e}"))?;
        if bytes.len() > limit {
            return Err(format!("{url}: download exceeds {limit} bytes"));
        }
        Ok(bytes)
    }
}

impl Github {
    pub fn new() -> Result<Self, String> {
        let client = Client::builder()
            .timeout(Duration::from_secs(60))
            .user_agent(concat!("neoc/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            api: ReleaseApi::from_env(|key| std::env::var(key).ok()),
            web: std::env::var("NEOC_GITHUB_URL").unwrap_or_else(|_| "https://github.com".into()),
        })
    }

    fn get(&self, request: RequestBuilder) -> Result<DownloadResponse, String> {
        let request = request.build().map_err(|e| e.to_string())?;
        let url = request.url().clone();
        let response = self
            .client
            .execute(request)
            .map_err(|e| format!("{url}: {e}"))?;
        Ok(DownloadResponse { url, response })
    }

    fn bytes(&self, url: &str, limit: usize) -> Result<Vec<u8>, String> {
        self.get(self.client.get(url))?.bytes(limit)
    }

    pub fn download(
        &self,
        repo: &str,
        requested: Option<&str>,
        loom_name: Option<&str>,
        target: Target,
    ) -> Result<Download, String> {
        let selection = requested.map_or_else(|| "latest".into(), |v| format!("tags/{v}"));
        let request = self.api.release(&self.client, repo, &selection);
        let response = self.get(request)?;
        // A pinned source ref may exist without a GitHub Release. Latest and asset requests require HTTP success.
        let (rev, assets) = if let Some(pin) =
            requested.filter(|_| response.response.status() == StatusCode::NOT_FOUND)
        {
            (pin.to_owned(), Vec::new())
        } else {
            let bytes = response.bytes(2 << 20)?;
            let release: Release = serde_json::from_slice(&bytes)
                .map_err(|e| format!("{repo} release {selection}: {e}"))?;
            (release.tag_name, release.assets)
        };
        component(&rev)?;
        if requested.is_some_and(|want| want != rev) {
            return Err(format!(
                "{repo}: requested {requested:?}, release names {rev}"
            ));
        }
        let source = Source {
            repo: repo.to_owned(),
            rev,
        };
        if assets.iter().any(|a| {
            a.name.starts_with("neoc-")
                && (a.name.ends_with(".tar.gz")
                    || a.name.ends_with(".tar.gz.sha256")
                    || a.name == "neoc-health-v1.json")
        }) {
            let mut package = self.native(source, &assets, target)?;
            if let Some(name) = loom_name {
                name.clone_into(&mut package.name);
            }
            return Ok(package);
        }
        self.luau(source, loom_name)
    }

    fn luau(&self, source: Source, loom_name: Option<&str>) -> Result<Download, String> {
        let Source { repo, rev } = &source;
        let bytes = self.bytes(
            &format!("{}/{repo}/archive/{rev}.zip", self.web),
            MAX_ARCHIVE,
        )?;
        if !bytes.starts_with(b"PK\x03\x04") {
            return Err(format!("{repo}@{rev}: expected a source zip"));
        }
        // A release types tag contains only declarations. A development pin names the whole neoc tree;
        // the scaffold's editor aliases point at this specific subtree inside it (decision 040).
        let types = (repo.eq_ignore_ascii_case("flying-dice/neoc")
            && loom_name == Some("neoc-types")
            && !rev.starts_with("types-v"))
        .then_some("tooling/neoc-types/types/");
        let files = Package::from_source_zip(&bytes, types)
            .map_err(|e| format!("{repo}@{rev}: {e}"))?
            .into_files();
        if let Some((path, _)) = files
            .iter()
            .find(|(path, content)| looks_native(path, content))
        {
            return Err(format!(
                "{repo}@{rev}: {path} is a binary in a source package; publish a native release"
            ));
        }
        let package = if let Some(text) = files.get("loom.config.luau") {
            let data = manifest::evaluate(
                std::str::from_utf8(text).map_err(|e| e.to_string())?,
                "loom.config.luau",
            )?;
            Some(
                serde_json::from_value::<Loom>(data)
                    .map_err(|e| format!("{repo}@{rev}: loom.config.luau: {e}"))?
                    .package,
            )
        } else {
            None
        };
        let name = loom_name
            .or_else(|| package.as_ref().map(|p| p.name.as_str()))
            .unwrap_or_else(|| repo.rsplit('/').next().unwrap_or(repo))
            .to_owned();
        component(&name)?;
        let children = children(
            &name,
            package.map_or_else(BTreeMap::new, |p| p.dependencies),
        )?;
        let has_entry = |dir: &str| {
            ["init.luau", "init.lua"]
                .iter()
                .any(|f| files.contains_key(&format!("{dir}{f}")))
        };
        let entry = if !has_entry("") && has_entry("src/") {
            "/src"
        } else {
            ""
        }
        .into();
        Ok(Download {
            name,
            source,
            files,
            entry,
            children,
        })
    }

    fn checked_archive(
        &self,
        source: &Source,
        archive: &str,
        checksum: &str,
    ) -> Result<Vec<u8>, String> {
        let base = format!(
            "{}/{}/releases/download/{}",
            self.web, source.repo, source.rev
        );
        let sum_bytes = self.bytes(&format!("{base}/{checksum}"), 4096)?;
        let sum = std::str::from_utf8(&sum_bytes).map_err(|e| e.to_string())?;
        let mut fields = sum.split_whitespace();
        let digest = fields.next().unwrap_or_default();
        if fields.next().map(|f| f.trim_start_matches('*')) != Some(archive)
            || fields.next().is_some()
        {
            return Err(format!("{checksum}: expected one sha256 naming {archive}"));
        }
        let bytes = self.bytes(&format!("{base}/{archive}"), MAX_ARCHIVE)?;
        if sha256_hex(&bytes) != digest {
            return Err(format!("{archive}: checksum does not match {checksum}"));
        }
        Ok(bytes)
    }

    fn native(&self, source: Source, assets: &[Asset], target: Target) -> Result<Download, String> {
        let triple = match target {
            Target::LinuxX64 => "x86_64-unknown-linux-gnu",
            Target::LinuxArm64 => "aarch64-unknown-linux-gnu",
            Target::MacosArm64 => "aarch64-apple-darwin",
            Target::WindowsX64 => {
                return Err(format!(
                    "{}@{}: native modules are not supported on Windows (decision 009)",
                    source.repo, source.rev
                ));
            }
        };
        let version = source.rev.strip_prefix('v').unwrap_or(&source.rev);
        let suffix = format!("-{version}-{triple}.tar.gz");
        let candidates: Vec<_> = assets
            .iter()
            .filter_map(|a| {
                Some((
                    &a.name,
                    a.name.strip_prefix("neoc-")?.strip_suffix(&suffix)?,
                ))
            })
            .collect();
        let [(archive, name)] = candidates.as_slice() else {
            return Err(format!(
                "{}@{}: expected one native archive for {target}",
                source.repo, source.rev
            ));
        };
        if !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            || name.as_bytes().first().is_none_or(u8::is_ascii_digit)
        {
            return Err(format!(
                "{archive}: '{name}' is not a native module identifier"
            ));
        }
        component(name)?;
        let checksum = format!("{archive}.sha256");
        if !assets.iter().any(|a| a.name == checksum) {
            return Err(format!("missing {checksum}"));
        }
        let bytes = self.checked_archive(&source, archive, &checksum)?;
        if !bytes.starts_with(&[0x1f, 0x8b]) {
            return Err(format!("{archive}: expected a gzip archive"));
        }
        let mut files = Package::from_bytes(&bytes)
            .map_err(|e| e.to_string())?
            .into_files();
        let info: Native =
            serde_json::from_slice(files.get("manifest.json").ok_or("missing manifest.json")?)
                .map_err(|e| format!("manifest.json: {e}"))?;
        let library = format!("neoc-{name}.{}", target.library_extension());
        let types = format!("types/{name}.d.luau");
        if info.name != *name
            || info.target != triple
            || info.version != version
            || info.library != library
            || info.types != types
            || info.abi != neoc_abi::ABI
            || !files.contains_key(&types)
            || files.len() != 3
        {
            return Err(format!(
                "{archive}: manifest, ABI or contents disagree with the expected release"
            ));
        }
        let bytes = files
            .remove(&library)
            .ok_or_else(|| format!("{archive}: missing {library}"))?;
        if let Some(issue) = native_problem(
            name,
            target,
            env!("CARGO_PKG_VERSION"),
            neoc_abi::ABI,
            &bytes,
        ) {
            return Err(issue);
        }
        // The loader opens the symbol for the installed file's logical name, which also determines its grant.
        neoc_native::inspect_bytes(&bytes, name, &library)?;
        let stem = if name.starts_with("lib") {
            format!("lib{name}")
        } else {
            (*name).to_owned()
        };
        let entry = format!("/native/{target}/{stem}");
        files.insert(
            format!("{}.{}", &entry[1..], target.library_extension()),
            bytes,
        );
        Ok(Download {
            name: (*name).into(),
            source,
            files,
            entry,
            children: Vec::new(),
        })
    }
}

pub(super) fn project_dependencies(source: &str) -> Result<Vec<Child>, String> {
    let config = manifest::evaluate(source, "loom.config.luau")?;
    let package: Loom =
        serde_json::from_value(config).map_err(|e| format!("loom.config.luau: {e}"))?;
    children(&package.package.name, package.package.dependencies)
}

fn children(name: &str, dependencies: BTreeMap<String, Dependency>) -> Result<Vec<Child>, String> {
    let mut children = Vec::new();
    for (alias, spec) in dependencies {
        if spec.kind != "github" {
            return Err(format!(
                "{name}: dependency {alias} uses unsupported source kind '{}'",
                spec.kind
            ));
        }
        let url = repository_from_url(&spec.source)
            .ok_or_else(|| format!("{name}: dependency {alias} needs a public GitHub source"))?;
        let repo = repository(url)?;
        component(&alias)?;
        component(&spec.rev)?;
        let installed = spec.name.unwrap_or_else(|| alias.clone());
        component(&installed)?;
        children.push(Child {
            alias,
            name: installed,
            source: Source {
                repo,
                rev: spec.rev,
            },
        });
    }
    Ok(children)
}

#[derive(Deserialize)]
struct Loom {
    package: LuauPackage,
}
#[derive(Deserialize)]
struct LuauPackage {
    name: String,
    #[serde(default)]
    dependencies: BTreeMap<String, Dependency>,
}
#[cfg(test)]
mod tests;

#[derive(Deserialize)]
struct Native {
    name: String,
    target: String,
    version: String,
    library: String,
    types: String,
    abi: String,
}
