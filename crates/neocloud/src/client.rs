//! The control API as the command line uses it: one authenticated HTTP client for a node (or its load balancer).

use crate::package;
use anyhow::{Context as _, bail};
use serde_json::{Value, json};
use std::path::Path;

#[derive(Clone)]
pub struct Client {
    base: String,
    token: Option<String>,
    http: reqwest::Client,
}

/// An app revision a deploy made live.
pub struct Deployed {
    pub app: String,
    pub revision: String,
    /// The modules the app declares in `neocloud.json`'s `apis` that aren't granted to it.
    pub pending: Vec<String>,
    /// The modules the app is granted after this deploy.
    pub granted: Vec<String>,
}

/// Whether a deploy grants the modules the app declares.
#[derive(Clone, Copy)]
pub enum Grant {
    /// No: they stay pending until someone grants them.
    Nothing,
    /// Yes, recorded as granted by the command line (`cli`) or by `dev`.
    Declared(&'static str),
}

impl Client {
    pub fn new(url: &str, token: Option<String>) -> Self {
        Self { base: url.trim_end_matches('/').to_owned(), token, http: reqwest::Client::new() }
    }

    pub async fn send(&self, method: &str, path: &str, body: Option<Value>) -> anyhow::Result<Value> {
        let method = reqwest::Method::from_bytes(method.as_bytes())?;
        let mut request = self.http.request(method, format!("{}{path}", self.base));
        if let Some(body) = body {
            request = request.json(&body);
        }
        self.execute(request).await
    }

    pub async fn install_package(
        &self,
        app: &str,
        name: &str,
        base: &str,
        bytes: Vec<u8>,
    ) -> anyhow::Result<Value> {
        let request = self
            .http
            .post(format!("{}/api/installs", self.base))
            .query(&[("app", app), ("name", name), ("base_revision", base)])
            .header("content-type", "application/vnd.neoc.app+ntar")
            .body(bytes);
        self.execute(request).await
    }

    async fn execute(&self, mut request: reqwest::RequestBuilder) -> anyhow::Result<Value> {
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        let response =
            request.send().await.with_context(|| format!("no NeoCloud node answered at {}", self.base))?;
        let status = response.status();
        let text = response.text().await?;
        let value: Value = if text.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap_or(Value::String(text))
        };
        if !status.is_success() {
            let message = value["error"].as_str().map_or_else(|| value.to_string(), str::to_owned);
            if status == reqwest::StatusCode::UNAUTHORIZED {
                bail!("{message} — pass --token or set NEOCLOUD_TOKEN");
            }
            bail!("{message} ({status})");
        }
        Ok(value)
    }

    /// Package the app (a directory, a `.zip`, a `.tar.gz` or a bundle file) and deploy it, making it live.
    pub async fn deploy(&self, dir: &Path, label: &str, grant: Grant) -> anyhow::Result<Deployed> {
        let (app, mut body) = package::read_app(dir)?;
        body.insert("label".to_owned(), json!(label));
        if let Grant::Declared(by) = grant {
            body.insert("grant_declared".to_owned(), json!(true));
            body.insert("granted_by".to_owned(), json!(by));
        }
        let result =
            self.send("POST", &format!("/api/apps/{app}/deployments"), Some(Value::Object(body))).await?;
        let revision = result["revision"].as_str().unwrap_or_default().to_owned();
        let names = |key: &str| {
            result[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| m.as_str().map(str::to_owned))
                .collect()
        };
        Ok(Deployed { app, revision, pending: names("pending"), granted: names("granted") })
    }

    /// Send a sealed `.app.ntar` as it is (`bytes`, compressed or not) to be admitted by the node, and made live. `modules`
    /// are granted with it, besides what `grant` says.
    pub async fn deploy_ntar(
        &self,
        app: &str,
        bytes: Vec<u8>,
        label: &str,
        grant: Grant,
        modules: &[String],
    ) -> anyhow::Result<Deployed> {
        let mut query = vec![("label", label.to_owned()), ("format", "ntar".to_owned())];
        if let Grant::Declared(by) = grant {
            query.push(("grant_declared", "true".to_owned()));
            query.push(("granted_by", by.to_owned()));
        } else if !modules.is_empty() {
            query.push(("granted_by", "cli".to_owned()));
        }
        if !modules.is_empty() {
            query.push(("grant", modules.join(",")));
        }
        let request = self
            .http
            .post(format!("{}/api/apps/{app}/deployments", self.base))
            .query(&query)
            .header("content-type", "application/vnd.neoc.app+ntar")
            .body(bytes);
        let value = self.execute(request).await?;
        let names = |key: &str| {
            value[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| m.as_str().map(str::to_owned))
                .collect()
        };
        Ok(Deployed {
            app: app.to_owned(),
            revision: value["revision"].as_str().unwrap_or_default().to_owned(),
            pending: names("pending"),
            granted: names("granted"),
        })
    }

    /// An app's log lines after the line `after`, at most `limit`.
    pub async fn log_lines(&self, app: &str, after: i64, limit: i64) -> anyhow::Result<Vec<Value>> {
        let result =
            self.send("GET", &format!("/api/apps/{app}/logs?after={after}&limit={limit}"), None).await?;
        Ok(result["lines"].as_array().cloned().unwrap_or_default())
    }
}
