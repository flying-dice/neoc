//! The source port's GitLab Releases adapter: gitlab.com, or a self-managed GitLab (its web URL; `/api/v4` is added).
//! Releases come from `GET /projects/{id}/releases`; an app's archive is one of a release's asset links (usually a
//! file in the project's generic package registry, which CI uploads with its job token). GitLab has no prerelease
//! flag, so an upcoming release or a semver prerelease tag (`v1.2.0-rc.1`) counts as one.

use super::{
    Account, Listing, Release, SourcePort, check_asset_url, detail, read_limited, release_name,
    response_etag, same_origin, semver_prerelease,
};
use anyhow::{Context as _, anyhow};
use neocloud_ports::{BoxFuture, PortResult};
use serde::Deserialize;

pub struct GitLab {
    http: reqwest::Client,
}

impl GitLab {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    fn get(&self, url: &str, account: Account<'_>) -> reqwest::RequestBuilder {
        let request =
            self.http.get(url).header("user-agent", concat!("neocloud/", env!("CARGO_PKG_VERSION")));
        match account.token {
            // personal, project and group access tokens; never sent to another host
            Some(token) if same_origin(url, account.api) => request.header("private-token", token),
            _ => request,
        }
    }
}

async fn refused(response: reqwest::Response, missing: &str) -> anyhow::Result<reqwest::Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let detail = detail(response).await;
    Err(match status.as_u16() {
        404 => anyhow!("GitLab has {missing} (a private project needs a token with read_api)"),
        401 | 403 => anyhow!("GitLab refused the token: {detail}"),
        429 => anyhow!("GitLab's rate limit is used up; try again shortly"),
        _ => anyhow!("GitLab answered {status}: {detail}"),
    })
}

#[derive(Deserialize)]
struct GlRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    released_at: Option<String>,
    #[serde(default)]
    upcoming_release: bool,
    #[serde(default)]
    assets: GlAssets,
    #[serde(default, rename = "_links")]
    links: GlReleaseLinks,
}

#[derive(Deserialize, Default)]
struct GlReleaseLinks {
    /// The release's page.
    #[serde(default, rename = "self")]
    page: Option<String>,
}

#[derive(Deserialize, Default)]
struct GlAssets {
    /// Attached files. The generated `sources` archives are the raw repository, never an app archive.
    #[serde(default)]
    links: Vec<GlLink>,
}

#[derive(Deserialize)]
struct GlLink {
    name: String,
    url: String,
}

#[derive(Deserialize)]
struct User {
    username: String,
}

impl SourcePort for GitLab {
    fn kind(&self) -> &'static str {
        "gitlab"
    }

    fn title(&self) -> &'static str {
        "GitLab Releases"
    }

    fn api_url(&self, input: &str) -> Result<String, String> {
        let input = input.trim().trim_end_matches('/');
        if input.is_empty() {
            return Ok("https://gitlab.com/api/v4".to_owned());
        }
        if !input.starts_with("https://") && !input.starts_with("http://") {
            return Err("give a self-managed GitLab as its URL, like https://gitlab.example.com".into());
        }
        Ok(if input.ends_with("/api/v4") { input.to_owned() } else { format!("{input}/api/v4") })
    }

    /// The project path from `group/project`, `group/sub/project`, or a project URL (with or without `.git`, and with
    /// any `/-/…` page after it).
    fn parse_location(&self, input: &str, _account: Account<'_>) -> Option<String> {
        let text = input.trim();
        let text = text.split_once("/-/").map_or(text, |(project, _)| project).trim_end_matches('/');
        let text = text.strip_suffix(".git").unwrap_or(text);
        let text = text
            .split_once("://")
            .map_or(text, |(_, rest)| rest.split_once('/').map_or("", |(_, path)| path));
        let parts: Vec<&str> = text.split('/').collect();
        let part = |s: &&str| {
            !s.is_empty()
                && s.len() <= 255
                && !s.starts_with('.')
                && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        };
        (parts.len() >= 2 && parts.len() <= 20 && parts.iter().all(part)).then(|| parts.join("/"))
    }

    fn check<'a>(&'a self, account: Account<'a>) -> BoxFuture<'a, PortResult<String>> {
        Box::pin(async move {
            if account.token.is_none() {
                let response = self
                    .get(&format!("{}/projects?per_page=1&simple=true", account.api), account)
                    .send()
                    .await
                    .context("GitLab didn't answer")?;
                refused(response, "no API here").await?;
                return Ok("no token: public projects only".to_owned());
            }
            let response = self
                .get(&format!("{}/user", account.api), account)
                .send()
                .await
                .context("GitLab didn't answer")?;
            let user: User = refused(response, "no user for this token").await?.json().await?;
            Ok(format!("signed in as {}", user.username))
        })
    }

    fn releases<'a>(
        &'a self,
        account: Account<'a>,
        project: &'a str,
        etag: Option<&'a str>,
    ) -> BoxFuture<'a, PortResult<Listing>> {
        Box::pin(async move {
            let url = format!(
                "{}/projects/{}/releases?per_page={}",
                account.api,
                neocloud_domain::percent::encode(project),
                super::RELEASES_READ
            );
            let mut request = self.get(&url, account);
            if let Some(etag) = etag {
                request = request.header("if-none-match", etag);
            }
            let response = request.send().await.context("GitLab didn't answer")?;
            if response.status() == reqwest::StatusCode::NOT_MODIFIED {
                return Ok(Listing::Unchanged);
            }
            let response = refused(response, &format!("no project {project}")).await?;
            let etag = response_etag(&response);
            let listed: Vec<GlRelease> =
                response.json().await.context("GitLab answered something other than releases")?;
            let releases = listed
                .into_iter()
                .map(|r| Release {
                    name: release_name(r.name, &r.tag_name),
                    prerelease: r.upcoming_release || semver_prerelease(&r.tag_name),
                    tag: r.tag_name,
                    published_at: r.released_at,
                    web_url: r.links.page,
                    assets: r
                        .assets
                        .links
                        .into_iter()
                        .map(|l| super::Asset { name: l.name, url: l.url, size: None })
                        .collect(),
                })
                .collect();
            Ok(Listing::Releases { releases, etag })
        })
    }

    fn download<'a>(&'a self, account: Account<'a>, url: &'a str) -> BoxFuture<'a, PortResult<Vec<u8>>> {
        Box::pin(async move {
            check_asset_url(url, account.api, false)?;
            let response = self.get(url, account).send().await.context("the asset's host didn't answer")?;
            read_limited(refused(response, "no such asset").await?).await
        })
    }

    fn webhook_help(&self, project: &str) -> String {
        format!(
            "On GitLab: {project} → Settings → Webhooks → Add new webhook, with this URL and Releases events."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCOUNT: Account<'static> = Account { api: "https://gitlab.example.com/api/v4", token: None };

    #[test]
    fn projects_and_hosts_are_read_from_what_people_type() {
        let gitlab = GitLab::new(reqwest::Client::new());
        for (input, project) in [
            ("group/project", "group/project"),
            ("https://gitlab.com/group/sub/project.git", "group/sub/project"),
            ("https://gitlab.example.com/group/project/-/releases", "group/project"),
        ] {
            assert_eq!(gitlab.parse_location(input, ACCOUNT).as_deref(), Some(project), "{input}");
        }
        for input in ["project", "group/../x", "group/.hidden"] {
            assert_eq!(gitlab.parse_location(input, ACCOUNT), None, "{input}");
        }
        assert_eq!(gitlab.api_url("").unwrap(), "https://gitlab.com/api/v4");
        assert_eq!(
            gitlab.api_url("https://gitlab.example.com/").unwrap(),
            "https://gitlab.example.com/api/v4"
        );
        assert!(gitlab.api_url("gitlab.example.com").is_err());
    }
}
