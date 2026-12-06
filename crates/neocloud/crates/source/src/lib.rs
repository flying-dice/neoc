//! The source port: apps installed from release archives, kept in step with where they are published.
//!
//! - A **catalog app** has its own source: the host's kind (`github`, `gitlab`), its API (the public host, or a
//!   self-hosted one from its URL), the location (`owner/repo`, `group/project`), an optional token sealed under the
//!   cluster key, and an asset pattern. It is entered with the app, in the dashboard; nothing is configured on the
//!   node beforehand, and the platform keeps no shared accounts.
//! - Each release may carry several assets (`.tar.gz`, `.zip` or a `.luau` bundle); the app takes the one its pattern
//!   matches, so one repository can publish many apps. An archive is the app's directory with its `neocloud.json`
//!   manifest at the root, made by CI with nothing but `tar` or `zip`; it is read by `neoc-package`, like every deploy.
//! - **Sync** fetches the releases into the catalog: a webhook (a secret URL whose deliveries only start a fetch),
//!   every node's poll, or "sync now". With auto-deploy on, the newest release goes live and newer prereleases become
//!   previews; with it off, the catalog shows what is available and a person picks the version (`catalog`).
//!
//! Everything that differs between hosts sits behind `SourcePort`; an object store (S3) is one more adapter.

pub mod catalog;
pub mod github;
pub mod gitlab;

pub use catalog::{Catalog, CatalogError};
use neocloud_ports::{Account, Asset, Listing, Release, SourcePort};

use anyhow::{Context as _, bail};
use neoc_package::{MAX_ARCHIVE, is_package_name};
use std::{collections::BTreeMap, sync::Arc, time::Duration};

/// Releases read per sync, newest first.
pub const RELEASES_READ: usize = 30;
/// How much of an error body is read, and how much of it is kept, for the message shown to people.
const ERROR_BODY_READ: usize = 4096;
const ERROR_DETAIL_KEPT: usize = 200;

/// The HTTP client the release hosts share: bounded connect and total time (so one stalled host can't stall the
/// poll), and redirects that stay on the scheme the request began with (a download may be handed to the host's
/// storage, never downgraded to plain HTTP).
pub fn http_client() -> reqwest::Client {
    let redirects = reqwest::redirect::Policy::custom(|attempt| {
        let same_scheme =
            attempt.previous().first().is_none_or(|first| first.scheme() == attempt.url().scheme());
        if attempt.previous().len() >= 5 || !same_scheme { attempt.stop() } else { attempt.follow() }
    });
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .redirect(redirects)
        .build()
        .unwrap_or_default()
}

/// The release hosts this node can talk to, by kind. They hold no accounts: each call is given one.
pub struct Providers(BTreeMap<&'static str, Arc<dyn SourcePort>>);

impl Providers {
    /// The given adapters, by their kinds.
    pub fn new(adapters: impl IntoIterator<Item = Arc<dyn SourcePort>>) -> Self {
        Self(adapters.into_iter().map(|adapter| (adapter.kind(), adapter)).collect())
    }

    /// GitHub and GitLab Releases, reached with `http`.
    pub fn standard(http: &reqwest::Client) -> Self {
        Self::new([
            Arc::new(github::GitHub::new(http.clone())) as Arc<dyn SourcePort>,
            Arc::new(gitlab::GitLab::new(http.clone())),
        ])
    }

    pub fn get(&self, kind: &str) -> Option<&Arc<dyn SourcePort>> {
        self.0.get(kind)
    }

    pub fn all(&self) -> impl Iterator<Item = &Arc<dyn SourcePort>> {
        self.0.values()
    }
}

/// `scheme://host[:port]` of a URL.
pub fn origin(url: &str) -> Option<&str> {
    let (scheme, rest) = url.split_once("://")?;
    let end = rest.find('/').unwrap_or(rest.len());
    url.get(..scheme.len() + 3 + end)
}

/// Whether a download URL is on the source's own host, the only place its token may be sent.
pub fn same_origin(url: &str, api: &str) -> bool {
    origin(url).is_some_and(|o| Some(o.to_lowercase()) == origin(api).map(str::to_lowercase))
}

/// The message a host put in an error body (`{"message": …}`), or the body, shortened. Reads at most 4 KiB of it.
pub async fn detail(mut response: reqwest::Response) -> String {
    let mut body = Vec::new();
    while body.len() < ERROR_BODY_READ {
        match response.chunk().await {
            Ok(Some(chunk)) => body.extend_from_slice(&chunk),
            _ => break,
        }
    }
    let text = String::from_utf8_lossy(&body).into_owned();
    let message = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v.get("message").map(|m| m.as_str().map_or_else(|| m.to_string(), str::to_owned)))
        .unwrap_or(text);
    message.chars().take(ERROR_DETAIL_KEPT).collect()
}

/// A release's display name: the host's, or the tag when the host left it blank.
pub fn release_name(name: Option<String>, tag: &str) -> String {
    name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| tag.to_owned())
}

/// The `ETag` a response carries.
pub fn response_etag(response: &reqwest::Response) -> Option<String> {
    response.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_owned)
}

/// A self-hosted API from what a person typed as the host's URL: `public` (the public host's API) when the input is
/// empty or one of `public_inputs`, else the web URL with `suffix` (`/api/v3`, `/api/v4`) added once. `hint` is the
/// refusal for something that isn't a URL.
pub fn api_url_with(
    input: &str,
    public_inputs: &[&str],
    public: &str,
    suffix: &str,
    hint: &str,
) -> Result<String, String> {
    let input = input.trim().trim_end_matches('/');
    if input.is_empty() || public_inputs.contains(&input) {
        return Ok(public.to_owned());
    }
    if !input.starts_with("https://") && !input.starts_with("http://") {
        return Err(hint.to_owned());
    }
    Ok(if input.ends_with(suffix) { input.to_owned() } else { format!("{input}{suffix}") })
}

/// The path a person means by a location: the input with any page after `marker` (`/releases`, `/-/`), a trailing
/// `/` and `.git`, and a URL's scheme and host taken off.
pub fn location_path<'a>(input: &'a str, marker: &str) -> &'a str {
    let text = input.trim();
    let text = text.split_once(marker).map_or(text, |(path, _)| path).trim_end_matches('/');
    let text = text.strip_suffix(".git").unwrap_or(text);
    text.split_once("://").map_or(text, |(_, rest)| rest.split_once('/').map_or("", |(_, path)| path))
}

/// Send a release listing, conditional on the `ETag` of the last one: `None` when the host answers 304 (nothing
/// changed, and no rate limit spent). `host` names it in the error when it doesn't answer.
pub async fn send_listing(
    request: reqwest::RequestBuilder,
    etag: Option<&str>,
    host: &str,
) -> anyhow::Result<Option<reqwest::Response>> {
    let request = match etag {
        Some(etag) => request.header("if-none-match", etag),
        None => request,
    };
    let response = request.send().await.with_context(|| format!("{host} didn't answer"))?;
    Ok((response.status() != reqwest::StatusCode::NOT_MODIFIED).then_some(response))
}

/// A download URL an adapter may fetch. A release's asset links come from the host's JSON, which a hostile repository
/// controls, so they are checked before anything is requested. Always refused: another scheme than http(s), and an
/// address on the link-local range (cloud metadata services). With `own_host_only`, the URL must also be on the
/// source's own origin (GitHub's assets always are); without it, an asset may live elsewhere (a GitLab release may
/// link a mirror), and the token is withheld there.
pub fn check_asset_url(url: &str, api: &str, own_host_only: bool) -> anyhow::Result<()> {
    if own_host_only && !same_origin(url, api) {
        bail!(
            "the asset is hosted somewhere other than the source's own host, which this kind of source may not name"
        );
    }
    let Some(origin) = origin(url).filter(|o| o.starts_with("http://") || o.starts_with("https://")) else {
        bail!("an asset must be an http or https URL");
    };
    let authority = origin.split_once("://").map_or("", |(_, rest)| rest);
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = host
        .strip_prefix('[')
        .and_then(|v6| v6.split_once(']'))
        .map_or_else(|| host.split(':').next().unwrap_or(host), |(addr, _)| addr);
    let blocked = host.parse::<std::net::IpAddr>().is_ok_and(|ip| match ip {
        std::net::IpAddr::V4(v4) => v4.is_link_local() || v4.is_unspecified(),
        std::net::IpAddr::V6(v6) => v6.is_unicast_link_local() || v6.is_unspecified(),
    });
    if blocked {
        bail!("an asset may not be fetched from a link-local address");
    }
    Ok(())
}

/// Read a download up to `MAX_ARCHIVE`.
pub async fn read_limited(mut response: reqwest::Response) -> anyhow::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_ARCHIVE {
            bail!("the archive is over 64 MiB");
        }
    }
    Ok(bytes)
}

/// Whether a tag names a semver prerelease (`v1.2.0-rc.1`, `notes-v2.0.0-beta`), for hosts without a prerelease flag.
pub fn semver_prerelease(tag: &str) -> bool {
    let bytes = tag.as_bytes();
    (0..bytes.len()).any(|start| {
        if start > 0 && bytes.get(start - 1).is_some_and(u8::is_ascii_digit) {
            return false;
        }
        let mut i = start;
        for part in 0..3 {
            let digits =
                bytes.get(i..).map_or(0, |rest| rest.iter().take_while(|b| b.is_ascii_digit()).count());
            if digits == 0 {
                return false;
            }
            i += digits;
            if part < 2 {
                if bytes.get(i) != Some(&b'.') {
                    return false;
                }
                i += 1;
            }
        }
        bytes.get(i) == Some(&b'-')
    })
}

/// Whether an asset name matches a pattern where `*` is any run of characters (case-insensitive).
pub fn glob(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.to_lowercase(), name.to_lowercase());
    let parts: Vec<&str> = pattern.split('*').collect();
    let (Some(first), Some(last)) = (parts.first(), parts.last()) else { return false };
    if parts.len() == 1 {
        return pattern == name;
    }
    if !name.starts_with(first) || !name.ends_with(last) || name.len() < first.len() + last.len() {
        return false;
    }
    let mut rest = name.get(first.len()..name.len() - last.len()).unwrap_or_default();
    for part in parts.iter().skip(1).take(parts.len().saturating_sub(2)) {
        match rest.find(part) {
            Some(at) => rest = rest.get(at + part.len()..).unwrap_or_default(),
            None => return false,
        }
    }
    true
}

/// The asset an app takes from a release: the one its pattern matches, or with no pattern the release's only
/// package (`.tar.gz`, `.zip` or `.luau`). Errs with what to do when there are none or several.
pub fn pick<'a>(assets: &'a [Asset], pattern: &str) -> Result<&'a Asset, String> {
    let matching: Vec<&Asset> = assets
        .iter()
        .filter(|a| if pattern.is_empty() { is_package_name(&a.name) } else { glob(pattern, &a.name) })
        .collect();
    match matching.as_slice() {
        [one] => Ok(one),
        [] if pattern.is_empty() => Err("the release has no .tar.gz, .zip or .luau asset".into()),
        [] => Err(format!("no asset matches {pattern}")),
        many => Err(format!(
            "{} assets match{}: set an asset pattern",
            many.len(),
            if pattern.is_empty() { "" } else { " the pattern" }
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_is_checked_before_it_is_fetched() {
        let api = "https://api.github.com";
        assert!(check_asset_url("https://api.github.com/repos/o/r/releases/assets/1", api, true).is_ok());
        assert!(check_asset_url("https://mirror.example/x.tar.gz", api, true).is_err());
        assert!(check_asset_url("https://mirror.example/x.tar.gz", api, false).is_ok());
        for url in [
            "http://169.254.169.254/latest/meta-data",
            "http://[fe80::1]/x",
            "file:///etc/passwd",
            "ftp://host/x",
            "http://0.0.0.0/x",
        ] {
            assert!(check_asset_url(url, api, false).is_err(), "{url}");
        }
    }

    #[test]
    fn an_asset_is_picked_by_pattern_or_as_the_only_archive() {
        let assets = |names: &[&str]| {
            names
                .iter()
                .map(|n| Asset { name: (*n).to_owned(), url: String::new(), size: None })
                .collect::<Vec<_>>()
        };
        let two = assets(&["notes-1.2.0.tar.gz", "hello-1.2.0.tar.gz", "checksums.txt"]);
        assert_eq!(pick(&two, "notes-*.tar.gz").unwrap().name, "notes-1.2.0.tar.gz");
        assert!(pick(&two, "").unwrap_err().contains("2 assets"));
        assert_eq!(pick(&assets(&["app.tgz", "notes.txt"]), "").unwrap().name, "app.tgz");
        assert_eq!(pick(&assets(&["app.zip", "notes.txt"]), "").unwrap().name, "app.zip");
        assert_eq!(pick(&assets(&["app.luau", "notes.txt"]), "").unwrap().name, "app.luau");
        assert!(pick(&assets(&["notes.txt"]), "").is_err());
        assert!(glob("*notes*", "the-NOTES-app.tar.gz") && !glob("notes-*.tar.gz", "hello-1.tar.gz"));
    }

    #[test]
    fn prereleases_are_read_from_semver_tags() {
        for tag in ["v1.2.0-rc.1", "notes-v2.0.0-beta", "1.0.0-alpha"] {
            assert!(semver_prerelease(tag), "{tag}");
        }
        for tag in ["v1.2.0", "notes-v2.0.0", "release-2024-05-01", "v1.2"] {
            assert!(!semver_prerelease(tag), "{tag}");
        }
    }

    #[test]
    fn a_token_goes_only_to_its_hosts_origin() {
        assert!(same_origin(
            "https://gitlab.example.com/api/v4/projects/1/packages/generic/x",
            "https://gitlab.example.com/api/v4"
        ));
        assert!(!same_origin("https://evil.example/x", "https://gitlab.example.com/api/v4"));
        assert!(!same_origin("https://gitlab.example.com.evil/x", "https://gitlab.example.com/api/v4"));
    }
}
