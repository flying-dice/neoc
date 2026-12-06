//! The source port's GitHub Releases adapter: github.com, or GitHub Enterprise (its web URL; `/api/v3` is added).
//! Releases come from `GET /repos/{owner}/{repo}/releases` (with `ETag`s, so an unchanged repository costs no rate
//! limit), and assets from their API URL with `Accept: application/octet-stream`.

use super::{
    Account, Listing, Release, SourcePort, check_asset_url, detail, read_limited, release_name,
    response_etag, same_origin,
};
use anyhow::{Context as _, anyhow};
use neocloud_ports::{BoxFuture, PortResult};
use serde::Deserialize;

pub struct GitHub {
    http: reqwest::Client,
}

impl GitHub {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    fn get(&self, url: &str, account: Account<'_>) -> reqwest::RequestBuilder {
        let request = self
            .http
            .get(url)
            .header("user-agent", concat!("neocloud/", env!("CARGO_PKG_VERSION")))
            .header("x-github-api-version", "2022-11-28");
        match account.token {
            Some(token) if same_origin(url, account.api) => request.bearer_auth(token),
            _ => request,
        }
    }
}

/// An error for each way GitHub says no, in words that say what to do about it.
async fn refused(response: reqwest::Response, missing: &str) -> anyhow::Result<reqwest::Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let rate_limited = response.headers().get("x-ratelimit-remaining").is_some_and(|v| v.as_bytes() == b"0");
    let detail = detail(response).await;
    Err(match status.as_u16() {
        404 => anyhow!("GitHub has {missing} (a private repository needs a token that can read it)"),
        401 => anyhow!("GitHub refused the token: {detail}"),
        403 | 429 if rate_limited => anyhow!("GitHub's rate limit is used up; a token raises it"),
        _ => anyhow!("GitHub answered {status}: {detail}"),
    })
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    /// The API URL: downloads with `Accept: application/octet-stream`, private repositories included.
    url: String,
    #[serde(default)]
    size: Option<i64>,
}

#[derive(Deserialize)]
struct User {
    login: String,
}

impl SourcePort for GitHub {
    fn kind(&self) -> &'static str {
        "github"
    }

    fn title(&self) -> &'static str {
        "GitHub Releases"
    }

    fn api_url(&self, input: &str) -> Result<String, String> {
        let input = input.trim().trim_end_matches('/');
        if input.is_empty() || input == "https://github.com" || input == "https://api.github.com" {
            return Ok("https://api.github.com".to_owned());
        }
        if !input.starts_with("https://") && !input.starts_with("http://") {
            return Err("give GitHub Enterprise as its URL, like https://github.example.com".into());
        }
        Ok(if input.ends_with("/api/v3") { input.to_owned() } else { format!("{input}/api/v3") })
    }

    /// `owner/name` from `owner/name` or a repository URL (with or without `.git`).
    fn parse_location(&self, input: &str, _account: Account<'_>) -> Option<String> {
        let text = input.trim();
        let text = text.split_once("/releases").map_or(text, |(repo, _)| repo).trim_end_matches('/');
        let text = text.strip_suffix(".git").unwrap_or(text);
        let text = text
            .split_once("://")
            .map_or(text, |(_, rest)| rest.split_once('/').map_or("", |(_, path)| path));
        let (owner, name) = text.split_once('/')?;
        let part = |s: &str| {
            !s.is_empty()
                && s.len() <= 100
                && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        };
        (part(owner) && part(name) && !owner.contains('.') && name != "." && name != "..")
            .then(|| format!("{owner}/{name}"))
    }

    fn check<'a>(&'a self, account: Account<'a>) -> BoxFuture<'a, PortResult<String>> {
        Box::pin(async move {
            if account.token.is_none() {
                let response = self
                    .get(&format!("{}/rate_limit", account.api), account)
                    .send()
                    .await
                    .context("GitHub didn't answer")?;
                refused(response, "no API here").await?;
                return Ok("no token: public repositories only".to_owned());
            }
            let response = self
                .get(&format!("{}/user", account.api), account)
                .send()
                .await
                .context("GitHub didn't answer")?;
            let user: User = refused(response, "no user for this token").await?.json().await?;
            Ok(format!("signed in as {}", user.login))
        })
    }

    fn releases<'a>(
        &'a self,
        account: Account<'a>,
        repo: &'a str,
        etag: Option<&'a str>,
    ) -> BoxFuture<'a, PortResult<Listing>> {
        Box::pin(async move {
            let url = format!("{}/repos/{repo}/releases?per_page={}", account.api, super::RELEASES_READ);
            let mut request = self.get(&url, account).header("accept", "application/vnd.github+json");
            if let Some(etag) = etag {
                request = request.header("if-none-match", etag);
            }
            let response = request.send().await.context("GitHub didn't answer")?;
            if response.status() == reqwest::StatusCode::NOT_MODIFIED {
                return Ok(Listing::Unchanged);
            }
            let response = refused(response, &format!("no repository {repo}")).await?;
            let etag = response_etag(&response);
            let listed: Vec<GhRelease> =
                response.json().await.context("GitHub answered something other than releases")?;
            let releases = listed
                .into_iter()
                .filter(|r| !r.draft)
                .map(|r| Release {
                    name: release_name(r.name, &r.tag_name),
                    tag: r.tag_name,
                    prerelease: r.prerelease,
                    published_at: r.published_at,
                    web_url: r.html_url,
                    assets: r
                        .assets
                        .into_iter()
                        .map(|a| super::Asset { name: a.name, url: a.url, size: a.size })
                        .collect(),
                })
                .collect();
            Ok(Listing::Releases { releases, etag })
        })
    }

    fn download<'a>(&'a self, account: Account<'a>, url: &'a str) -> BoxFuture<'a, PortResult<Vec<u8>>> {
        Box::pin(async move {
            check_asset_url(url, account.api, true)?;
            // the API redirects to storage with a signed URL; the token isn't sent on to another host
            let response = self
                .get(url, account)
                .header("accept", "application/octet-stream")
                .send()
                .await
                .context("GitHub didn't answer")?;
            read_limited(refused(response, "no such asset").await?).await
        })
    }

    fn webhook_help(&self, repo: &str) -> String {
        format!(
            "On GitHub: {repo} → Settings → Webhooks → Add webhook, with this URL and the Releases event."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCOUNT: Account<'static> = Account { api: "https://api.github.com", token: None };

    #[test]
    fn repositories_and_hosts_are_read_from_what_people_type() {
        let github = GitHub::new(reqwest::Client::new());
        for input in [
            "flying-dice/neoc",
            "https://github.com/flying-dice/neoc",
            "https://github.com/flying-dice/neoc/releases/tag/v1",
            "https://ghe.example.com/flying-dice/neoc.git",
        ] {
            assert_eq!(github.parse_location(input, ACCOUNT).as_deref(), Some("flying-dice/neoc"), "{input}");
        }
        for input in ["neoc", "a/b/c", "own.er/repo"] {
            assert_eq!(github.parse_location(input, ACCOUNT), None, "{input}");
        }
        assert_eq!(github.api_url("").unwrap(), "https://api.github.com");
        assert_eq!(github.api_url("https://ghe.example.com/").unwrap(), "https://ghe.example.com/api/v3");
    }
}
