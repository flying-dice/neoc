//! The source port: a release host (GitHub Releases, GitLab Releases, later an object store) apps are installed from.
//! Everything that differs between hosts sits behind [`SourcePort`]. The catalog service is in `neocloud-source`.

use crate::{BoxFuture, PortResult};

/// An app's source, as an adapter needs it: the host and the token.
#[derive(Clone, Copy)]
pub struct Account<'a> {
    /// The host's REST API, without a trailing slash (`https://api.github.com`, `https://<host>/api/v4`).
    pub api: &'a str,
    pub token: Option<&'a str>,
}

pub struct Release {
    pub tag: String,
    pub name: String,
    pub prerelease: bool,
    /// RFC 3339.
    pub published_at: Option<String>,
    /// The release's page on the host, for people.
    pub web_url: Option<String>,
    pub assets: Vec<Asset>,
}

#[derive(Debug)]
pub struct Asset {
    pub name: String,
    /// Where the adapter downloads it from (it adds the token only on the host's own origin).
    pub url: String,
    pub size: Option<i64>,
}

/// A location's releases, from a conditional request.
pub enum Listing {
    /// Nothing changed since the `ETag` was given.
    Unchanged,
    Releases {
        releases: Vec<Release>,
        etag: Option<String>,
    },
}

/// A release host.
pub trait SourcePort: Send + Sync {
    /// The kind in sources and the API: `github`, `gitlab`.
    fn kind(&self) -> &'static str;
    /// The name people know it by: "GitHub Releases".
    fn title(&self) -> &'static str;
    /// The API for what a person typed as the host's URL (empty: the public host). GitHub Enterprise and self-managed
    /// GitLab are given as their web URL, and the API path is added.
    fn api_url(&self, input: &str) -> Result<String, String>;
    /// The location's canonical form from what a person typed (a name or a URL on this host); `None` when it isn't one.
    fn parse_location(&self, input: &str, account: Account<'_>) -> Option<String>;
    /// Check the host and token: who the token signs in as, or why it can't.
    fn check<'a>(&'a self, account: Account<'a>) -> BoxFuture<'a, PortResult<String>>;
    /// The location's newest releases (drafts left out), newest first.
    fn releases<'a>(
        &'a self,
        account: Account<'a>,
        location: &'a str,
        etag: Option<&'a str>,
    ) -> BoxFuture<'a, PortResult<Listing>>;
    /// An asset's bytes, up to `neoc_package::MAX_ARCHIVE`.
    fn download<'a>(&'a self, account: Account<'a>, asset_url: &'a str)
    -> BoxFuture<'a, PortResult<Vec<u8>>>;
    /// Where to add the app's webhook URL on this host, for the dashboard. The webhook only starts a fetch: hosts
    /// need no signature scheme here, and nothing in a delivery is read.
    fn webhook_help(&self, location: &str) -> String;
}
