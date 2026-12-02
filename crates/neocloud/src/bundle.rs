//! What a deployment uploads: the app's Luau, its static files and its platform settings.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// One uploaded revision. Content-addressed: its id is the hash of this value, so the same bundle deployed twice is
/// one revision, and a node's cached copy can never be stale.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bundle {
    /// The Luau module run when a VM loads; it registers the app's handlers.
    #[serde(default = "default_entry")]
    pub entry: String,
    /// Luau modules and `public/` static files, by path.
    pub files: BTreeMap<String, String>,
    /// Plain-text environment variables (`require("neocloud:env")`).
    #[serde(default)]
    pub vars: BTreeMap<String, String>,
    /// UTC cron expressions that call `cron.on_schedule`.
    #[serde(default)]
    pub crons: Vec<String>,
    /// Queues the app consumes, with their settings.
    #[serde(default)]
    pub queues: BTreeMap<String, QueueSettings>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct QueueSettings {
    /// Deliveries after the first before a message is dead-lettered (default 3).
    #[serde(default)]
    pub max_retries: Option<i32>,
}

fn default_entry() -> String {
    "main.luau".to_owned()
}

const MAX_BUNDLE_BYTES: usize = 8 * 1024 * 1024;

impl Bundle {
    /// The revision id: the first 16 hex digits of the SHA-256 of the canonical JSON (maps are ordered).
    pub fn revision(&self) -> anyhow::Result<String> {
        let digest = Sha256::digest(serde_json::to_vec(self)?);
        Ok(digest.iter().take(8).fold(String::with_capacity(16), |mut hex, byte| {
            use std::fmt::Write as _;
            let _ = write!(hex, "{byte:02x}");
            hex
        }))
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.files.contains_key(&self.entry) {
            return Err(format!("the bundle has no entry `{}`", self.entry));
        }
        let size: usize = self.files.iter().map(|(path, body)| path.len() + body.len()).sum();
        if size > MAX_BUNDLE_BYTES {
            return Err("the bundle exceeds 8 MiB".to_owned());
        }
        for cron in &self.crons {
            crate::cron::Schedule::parse(cron).map_err(|error| format!("cron `{cron}`: {error}"))?;
        }
        if let Some(name) = self.queues.keys().find(|name| !valid_name(name)) {
            return Err(format!("queue `{name}`: use letters, digits, - and _"));
        }
        Ok(())
    }

    pub fn max_retries(&self, queue: &str) -> i32 {
        self.queues.get(queue).and_then(|settings| settings.max_retries).unwrap_or(3)
    }

    /// A static file under `public/` for a GET of `path`, with its content type.
    pub fn asset(&self, path: &str) -> Option<(&'static str, &str)> {
        let name =
            if path.ends_with('/') { format!("public{path}index.html") } else { format!("public{path}") };
        let body = self.files.get(&name)?;
        let kind = match name.rsplit('.').next().unwrap_or_default() {
            "html" => "text/html; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "js" | "mjs" => "text/javascript; charset=utf-8",
            "json" => "application/json",
            "svg" => "image/svg+xml",
            _ => "text/plain; charset=utf-8",
        };
        Some((kind, body.as_str()))
    }
}

/// App, queue and secret names: 1–48 letters, digits, `-` or `_`.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 48
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// App names are also hostnames: lowercase, digits and inner hyphens.
pub fn valid_app(name: &str) -> bool {
    let bytes = name.as_bytes();
    !name.is_empty()
        && name.len() <= 48
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && bytes.first() != Some(&b'-')
        && bytes.last() != Some(&b'-')
}
