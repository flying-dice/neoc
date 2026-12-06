//! An app in the catalog as the dashboard shows it.

use super::Catalog;
use anyhow::anyhow;
use serde_json::{Value, json};

/// Which synced release is live, which is the newest stable one with an archive, and whether the two differ.
fn release_summary(releases: &Value) -> (Option<Value>, Option<Value>, bool) {
    let list = releases.as_array().map_or(&[][..], Vec::as_slice);
    let live = list.iter().find(|r| r["live"] == true).map(|r| r["tag"].clone());
    let latest =
        list.iter().find(|r| r["prerelease"] == false && !r["asset"].is_null()).map(|r| r["tag"].clone());
    let update_available = latest.is_some() && latest != live;
    (live, latest, update_available)
}

impl Catalog {
    /// The app as the dashboard shows it: where it comes from (never the token), its webhook, and its synced releases.
    pub async fn view(&self, app: &str) -> anyhow::Result<Option<Value>> {
        let Some(source) = self.load(app).await? else { return Ok(None) };
        let port = self.port(&source).ok();
        let status = self
            .runtime()
            .store()
            .source_status(app)
            .await?
            .ok_or_else(|| anyhow!("{app} left the catalog while it was read"))?;
        let (live, latest, update_available) = release_summary(&status.releases);
        let public_api = port.and_then(|p| p.api_url("").ok());
        // empty when it is the public host, as the form takes it
        let host = if public_api.as_deref() == Some(source.api.as_str()) {
            String::new()
        } else {
            source.api.trim_end_matches("/api/v3").trim_end_matches("/api/v4").to_owned()
        };
        Ok(Some(json!({
            "app": app,
            "kind": source.kind,
            "source_title": port.map(|p| p.title()),
            "api": source.api,
            "host": host,
            "location": source.location,
            "token": source.token.is_some(),
            "who": status.who,
            "asset": source.asset,
            "auto_deploy": source.auto_deploy,
            "previews": source.previews,
            "title": status.title,
            "description": status.description,
            "sync_error": status.sync_error,
            "synced_at": status.synced_at,
            "polling_secs": self.polling().map(|d| d.as_secs()),
            "webhook": { "path": format!("/api/webhooks/{app}/{}", source.hook_token), "help": port.map(|p| p.webhook_help(&source.location)) },
            "live": live,
            "latest": latest,
            "update_available": update_available,
            "releases": status.releases,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_is_available_when_the_newest_stable_release_isnt_live() {
        let releases = json!([
            { "tag": "v2.0.0-rc.1", "prerelease": true, "asset": "a", "live": false },
            { "tag": "v1.1.0", "prerelease": false, "asset": "a", "live": false },
            { "tag": "v1.0.0", "prerelease": false, "asset": "a", "live": true },
        ]);
        let (live, latest, update) = release_summary(&releases);
        assert_eq!((live, latest, update), (Some(json!("v1.0.0")), Some(json!("v1.1.0")), true));
        let (_, _, none) =
            release_summary(&json!([{ "tag": "v1.0.0", "prerelease": false, "asset": "a", "live": true }]));
        assert!(!none);
        assert!(!release_summary(&json!([])).2);
    }
}
