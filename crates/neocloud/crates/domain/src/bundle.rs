//! What a deployment uploads: the app's Luau, its static files and its platform settings.

use neoc_package::Package;
use serde::{Deserialize, Serialize};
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
    /// Resources the app owns besides its defaults: named KV namespaces and SQL databases, each private unless shared.
    /// (Left out of the bundle when empty, so a bundle without them keeps its revision id.)
    #[serde(default, skip_serializing_if = "Resources::is_empty")]
    pub resources: Resources,
    /// Historical named bindings, retained so stored revisions can still run.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bindings: BTreeMap<String, Binding>,
    /// Canonical resource URIs and glob patterns this revision may require.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resource_allowlist: Vec<String>,
    /// Flat exports supplied by the entry module's return table.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub exports: BTreeMap<String, Export>,
    /// The modules the app `require`s (`"neocloud:kv"`, `"@neoc/json"`). A request: its VM can use only those that are
    /// also granted (see `apis`). A platform module may be written `@neocloud/kv`: it is held as `neocloud:kv`.
    /// (Left out of the bundle when empty, so a bundle without them keeps its revision id.)
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "crate::apis::deserialize_canonical"
    )]
    pub apis: Vec<String>,
    /// Maximum admitted HTTP requests per VM. Existing revisions execute serially.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_concurrency: Option<u8>,
    /// The sealed `.app.ntar` this revision came from, when it did (digest, target, ABI and native libraries): the node
    /// runs the stored archive, not these files. Left out when empty, so every other bundle keeps its revision id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ntar: Option<crate::ntar::NtarInfo>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct QueueSettings {
    /// Deliveries after the first before a message is dead-lettered (default 3).
    #[serde(default)]
    pub max_retries: Option<i32>,
    /// Other apps that may send to this queue through a binding (`"*"` or a list of apps); only the owner consumes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Share>,
}

/// Named resources an app owns. Its default KV namespace, queues and SQL schema need no declaring.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resources {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kv: BTreeMap<String, Grant>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sql: BTreeMap<String, Grant>,
}

impl Resources {
    pub fn is_empty(&self) -> bool {
        self.kv.is_empty() && self.sql.is_empty()
    }
}

/// Who besides the owner may bind a resource, and how.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    /// `"*"` for every app, or a list of apps. Left out: private to the owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Share>,
    /// What other apps may do: `"write"` (the default: read and write) or `"read"`.
    #[serde(default, skip_serializing_if = "Access::is_write")]
    pub access: Access,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Share {
    /// Must be `"*"`: every app.
    Everyone(String),
    Apps(Vec<String>),
}

impl Share {
    pub fn allows(&self, app: &str) -> bool {
        match self {
            Self::Everyone(star) => star == "*",
            Self::Apps(apps) => apps.iter().any(|a| a == app),
        }
    }

    fn check(&self) -> Result<(), String> {
        match self {
            Self::Everyone(star) if star == "*" => Ok(()),
            Self::Everyone(other) => Err(format!("share `{other}`: use \"*\" or a list of apps")),
            Self::Apps(apps) => apps
                .iter()
                .find(|a| !valid_app(a))
                .map_or(Ok(()), |a| Err(format!("share: `{a}` isn't an app name"))),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    #[default]
    Write,
    Read,
}

impl Access {
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
    fn is_write(&self) -> bool {
        *self == Self::Write
    }
}

/// A binding: exactly one of `kv`, `queue` or `sql`, naming `"<owner>/<resource>"`, or `"<resource>"` for the
/// app's own.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    /// The app deploys even when this binding can't resolve (the owner isn't on this node, or doesn't share it); using
    /// it then fails with the reason.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kv: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sql: Option<String>,
}

/// An exported function is private to its app unless shared.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Export {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Share>,
}

/// The kinds of resource a URI can address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Kv,
    Queue,
    Sql,
    Ipc,
}

impl Kind {
    pub fn scheme(self) -> &'static str {
        match self {
            Self::Kv => "kv",
            Self::Queue => "queue",
            Self::Sql => "sql",
            Self::Ipc => "ipc",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Kv => "KV namespace",
            Self::Queue => "queue",
            Self::Sql => "SQL database",
            Self::Ipc => "exported function",
        }
    }
}

impl Binding {
    /// The kind and the target (`owner/name` or `name`), when exactly one is given.
    pub fn target(&self) -> Result<(Kind, &str), String> {
        match (&self.kv, &self.queue, &self.sql) {
            (Some(t), None, None) => Ok((Kind::Kv, t)),
            (None, Some(t), None) => Ok((Kind::Queue, t)),
            (None, None, Some(t)) => Ok((Kind::Sql, t)),
            _ => Err("give exactly one of kv, queue or sql".into()),
        }
    }

    /// The owner (qualified) and the resource's name. The owner is written bare, in `app`'s own namespace, and
    /// defaults to `app` itself.
    pub fn owner_and_name(&self, app: &str) -> Result<(Kind, String, &str), String> {
        let (kind, target) = self.target()?;
        let (owner, name) = match target.split_once('/') {
            Some((owner, name)) if valid_app(owner) => (crate::app::sibling(app, owner), name),
            Some(_) => {
                return Err(format!("`{target}`: name it <app>/<resource>, or <resource> for the app's own"));
            }
            None => (app.to_owned(), target),
        };
        if !valid_name(name) {
            return Err(format!("`{target}`: name it <app>/<resource>, or <resource> for the app's own"));
        }
        Ok((kind, owner, name))
    }
}

fn default_entry() -> String {
    "main.luau".to_owned()
}

/// The largest bundle (file paths and bodies together) a node accepts.
pub const MAX_BUNDLE_BYTES: usize = 8 * 1024 * 1024;

impl Bundle {
    /// The revision id: the first 16 hex digits of the SHA-256 of the canonical JSON (maps are ordered).
    pub fn revision(&self) -> anyhow::Result<String> {
        let mut digest = crate::token::sha256_hex(&serde_json::to_vec(self)?);
        digest.truncate(16);
        Ok(digest)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.files.contains_key(&self.entry) {
            return Err(format!("the bundle has no entry `{}`", self.entry));
        }
        let size: usize = self.files.iter().map(|(path, body)| path.len() + body.len()).sum();
        if size > MAX_BUNDLE_BYTES {
            return Err("the bundle exceeds 8 MiB".to_owned());
        }
        if !(1..=32).contains(&self.http_concurrency.unwrap_or(1)) {
            return Err("http_concurrency must be between 1 and 32".to_owned());
        }
        crate::apis::check_declared(&self.apis)?;
        for cron in &self.crons {
            crate::cron::Schedule::parse(cron).map_err(|error| format!("cron `{cron}`: {error}"))?;
        }
        if let Some(name) = self.queues.keys().find(|name| !valid_name(name)) {
            return Err(format!("queue `{name}`: use letters, digits, - and _"));
        }
        for (name, settings) in &self.queues {
            if let Some(share) = &settings.share {
                share.check().map_err(|e| format!("queue `{name}`: {e}"))?;
            }
        }
        for (kind, resources) in [("kv", &self.resources.kv), ("sql", &self.resources.sql)] {
            for (name, grant) in resources {
                if !valid_name(name) && name != crate::resource::DEFAULT {
                    return Err(format!("{kind} `{name}`: use letters, digits, - and _"));
                }
                if let Some(share) = &grant.share {
                    share.check().map_err(|e| format!("{kind} `{name}`: {e}"))?;
                }
            }
        }
        // a database's Postgres schema and role are named from its name with hyphens as underscores: two names that
        // agree after that would be one database
        let mut roles = std::collections::BTreeMap::new();
        for name in self.resources.sql.keys() {
            if let Some(other) = roles.insert(name.replace('-', "_"), name) {
                return Err(format!(
                    "sql `{name}` and `{other}` are the same database to Postgres: rename one"
                ));
            }
        }
        for pattern in &self.resource_allowlist {
            crate::resource::check_pattern(pattern).map_err(|e| format!("resource_allowlist: {e}"))?;
        }
        for (name, export) in &self.exports {
            if !valid_name(name) {
                return Err(format!("export `{name}`: use letters, digits, - and _"));
            }
            if let Some(share) = &export.share {
                share.check().map_err(|e| format!("export `{name}`: {e}"))?;
            }
        }
        if !self.bindings.is_empty() {
            return Err("bindings have been replaced: declare concrete URIs or glob patterns in resource_allowlist and import a concrete URI with require".to_owned());
        }
        Ok(())
    }

    pub fn max_retries(&self, queue: &str) -> i32 {
        self.queues.get(queue).and_then(|settings| settings.max_retries).unwrap_or(3)
    }

    /// A static text file under `public/` for a GET of `path`, with its content type.
    pub fn asset(&self, path: &str) -> Option<(&'static str, &str)> {
        let name = asset_name(path);
        let body = self.files.get(&name)?;
        Some((content_type(&name).unwrap_or("text/plain; charset=utf-8"), body.as_str()))
    }
}

/// The file of an app a GET of `path` names under `public/` (a path ending in `/` is its `index.html`).
pub fn asset_name(path: &str) -> String {
    if path.ends_with('/') { format!("public{path}index.html") } else { format!("public{path}") }
}

/// The content type of a static file of this name, when its extension says (else text is served as plain text and bytes as
/// an octet stream).
pub fn content_type(name: &str) -> Option<&'static str> {
    Some(match name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "wasm" => "application/wasm",
        _ => return None,
    })
}

/// An app's files as a deployment body, the same whether they come from a directory, an archive, a bundle file or a
/// release.
#[derive(Debug)]
pub struct AppFiles {
    /// The name `neocloud.json` gives (`app`), if it gives one.
    pub app: Option<String>,
    /// The manifest's catalog fields: a display name, the version and a description.
    pub name: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    /// `neocloud.json`'s settings with `files` added: a `DeployBody` without its label.
    pub body: serde_json::Map<String, serde_json::Value>,
    /// Files that were left out because they aren't UTF-8 text.
    pub skipped: Vec<String>,
}

/// Whether a file (a path relative to the app's root, `/`-separated) is a Luau module: what `package.path` finds by
/// default (`.luau` and `.lua`).
pub fn is_module(path: &str) -> bool {
    #[allow(clippy::case_sensitive_file_extension_comparisons)]
    // module names are case-sensitive, like `require`
    let module = path.ends_with(".luau") || path.ends_with(".lua");
    module
}

/// Whether a file (a path relative to the app's root, `/`-separated) belongs in a bundle: Luau modules and everything
/// under `public/`. (The manifest is read from the package, and nothing hidden is in a package: see `neoc-package`.)
pub fn wanted(path: &str) -> bool {
    is_module(path) || path.starts_with("public/")
}

impl AppFiles {
    /// Build the body from an app's package (a directory, archive or bundle file read by `neoc-package`). Fails when the
    /// package holds a native library, the manifest isn't valid JSON, or the entry module is missing.
    pub fn from_package(package: Package) -> Result<Self, String> {
        if let Some(native) = package.natives().first() {
            return Err(format!(
                "`{native}` is a native library: an app's folder, archive or bundle carries none, and NeoCloud loads no \
                 native module until an app carries its own in its .app.ntar (NEOC-768); see \"Native modules\" in the \
                 NeoCloud README"
            ));
        }
        let mut settings =
            package.manifest(&["neocloud.json", "neoc.json"]).map_err(|e| e.to_string())?.unwrap_or_default();
        if settings.contains_key("ntar") {
            return Err(
                "`ntar` is the node's own record of a sealed app, not a setting: deploy the .app.ntar"
                    .to_owned(),
            );
        }
        // A package declares requirements. Only the deployment request can grant modules.
        for key in ["grant", "grant_declared", "granted_by"] {
            settings.remove(key);
        }
        // a neoc project's `allow` is what an app declares in `apis`; `main` is its `entry`
        if let Some(allow) = settings.remove("allow") {
            settings.entry("apis").or_insert(allow);
        }
        settings.insert("entry".to_owned(), serde_json::json!(Package::entry(&settings)));
        settings.remove("main");
        let mut texts = BTreeMap::new();
        let mut skipped = Vec::new();
        for (path, bytes) in package.into_files() {
            if !wanted(&path) {
                continue;
            }
            match String::from_utf8(bytes) {
                Ok(text) => {
                    texts.insert(path, text);
                }
                Err(_) => skipped.push(path),
            }
        }
        let mut text = |key: &str| match settings.remove(key) {
            Some(serde_json::Value::String(value)) => Some(value),
            _ => None,
        };
        let (app, name, version, description) =
            (text("app"), text("name"), text("version"), text("description"));
        let entry = settings.get("entry").and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
        if !texts.contains_key(&entry) {
            return Err(format!("there is no {entry}"));
        }
        settings.insert("files".to_owned(), serde_json::json!(texts));
        Ok(Self { app, name, version, description, body: settings, skipped })
    }
}

/// Queue, secret, resource and native module names: 1–48 letters, digits, `-` or `_` (apps use [`valid_app`]).
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 48
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// `Ok` for an app's name, bare (the default namespace) or qualified (`<namespace>~<app>`), else the one message every
/// seam shows for it. See [`crate::app::AppId`].
pub fn check_app(name: &str) -> Result<(), &'static str> {
    crate::app::check(name)
}

/// A bare app name, which is also a hostname: lowercase, digits and inner hyphens.
pub fn valid_app(name: &str) -> bool {
    let bytes = name.as_bytes();
    !name.is_empty()
        && name.len() <= 48
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && bytes.first() != Some(&b'-')
        && bytes.last() != Some(&b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_http_is_bounded_and_old_revisions_keep_their_encoding() {
        let mut app = bundle(r#"{"files":{"main.luau":""}}"#);
        assert!(!serde_json::to_value(&app).unwrap().as_object().unwrap().contains_key("http_concurrency"));
        for value in [0, 1, 16, 32, 33] {
            app.http_concurrency = Some(value);
            assert_eq!(app.validate().is_ok(), (1..=32).contains(&value));
        }
    }

    fn bundle(json: &str) -> Bundle {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn sql_databases_that_share_a_role_are_refused() {
        let clash = bundle(r#"{"files":{"main.luau":""},"resources":{"sql":{"a-b":{},"a_b":{}}}}"#);
        assert!(clash.validate().unwrap_err().contains("same database"));
        let fine = bundle(r#"{"files":{"main.luau":""},"resources":{"sql":{"a-b":{},"c_d":{}}}}"#);
        assert!(fine.validate().is_ok());
    }

    #[test]
    fn apis_are_validated_and_leave_the_revision_alone_when_empty() {
        let none = bundle(r#"{"files":{"main.luau":""}}"#);
        let empty = bundle(r#"{"files":{"main.luau":""},"apis":[]}"#);
        assert_eq!(none.revision().unwrap(), empty.revision().unwrap());
        let declared = bundle(r#"{"files":{"main.luau":""},"apis":["neocloud:http","@neoc/json"]}"#);
        assert!(declared.validate().is_ok() && declared.revision().unwrap() != none.revision().unwrap());
        let never = bundle(r#"{"files":{"main.luau":""},"apis":["@neoc/compile"]}"#);
        assert!(never.validate().unwrap_err().contains("`@neoc/compile`"));
    }

    #[test]
    fn a_platform_module_written_as_neocloud_scope_is_the_same_declaration_and_revision() {
        let colon = bundle(r#"{"files":{"main.luau":""},"apis":["neocloud:http","@neoc/json"]}"#);
        let scoped = bundle(r#"{"files":{"main.luau":""},"apis":["@neocloud/http","@neoc/json"]}"#);
        assert_eq!(scoped.apis, ["neocloud:http", "@neoc/json"]);
        assert_eq!(scoped.revision().unwrap(), colon.revision().unwrap());
        let twice = bundle(r#"{"files":{"main.luau":""},"apis":["neocloud:http","@neocloud/http"]}"#);
        assert!(twice.validate().unwrap_err().contains("`neocloud:http` is listed twice"));
        let unknown = bundle(r#"{"files":{"main.luau":""},"apis":["@neocloud/nope"]}"#);
        assert!(unknown.validate().unwrap_err().contains("`@neocloud/nope`"));
        let lute = bundle(r#"{"files":{"main.luau":""},"apis":["@lute/crypto"]}"#);
        assert!(lute.validate().is_ok());
        let process = bundle(r#"{"files":{"main.luau":""},"apis":["@lute/process"]}"#);
        assert!(process.validate().unwrap_err().contains("`@lute/process`"));
    }

    #[test]
    fn only_modules_and_public_files_are_wanted() {
        assert!(
            !wanted("README.md")
                && !wanted("neocloud.json")
                && wanted("lib/util.luau")
                && wanted("public/a.css")
        );
    }

    fn package(files: &[(&str, &str)]) -> Package {
        Package::from_files(files.iter().map(|(p, s)| ((*p).to_owned(), s.as_bytes().to_vec())))
    }

    #[test]
    fn an_apps_files_come_from_a_package_with_its_manifest_and_a_native_library_is_refused() {
        let app = AppFiles::from_package(package(&[
            (
                "neocloud.json",
                r#"{"app":"hi","name":"Hi","version":"1","main":"src/app.luau","allow":["@neoc/json"]}"#,
            ),
            ("src/app.luau", "return 1"),
            ("lib/util.luau", "return 2"),
            ("public/index.html", "x"),
            ("README.md", "x"),
        ]))
        .unwrap();
        assert_eq!(
            (app.app.as_deref(), app.name.as_deref(), app.version.as_deref()),
            (Some("hi"), Some("Hi"), Some("1"))
        );
        assert_eq!(app.body["entry"], "src/app.luau");
        assert_eq!(app.body["apis"], serde_json::json!(["@neoc/json"]));
        assert_eq!(
            app.body["files"].as_object().map(|f| f.keys().cloned().collect::<Vec<_>>()),
            Some(vec!["lib/util.luau".into(), "public/index.html".into(), "src/app.luau".into()])
        );
        assert!(AppFiles::from_package(package(&[("main.luau", "x")])).is_ok());
        assert!(
            AppFiles::from_package(package(&[("neoc.json", "{}")])).unwrap_err().contains("no main.luau")
        );
        let native =
            AppFiles::from_package(package(&[("main.luau", "x"), ("native/m.dylib", "elf")])).unwrap_err();
        assert!(
            native.contains("carries none")
                && native.contains("NEOC-768")
                && native.contains("native/m.dylib"),
            "{native}"
        );
    }

    #[test]
    fn app_names_have_one_message() {
        assert!(check_app("notes-2").is_ok() && check_app("dev~notes-2").is_ok());
        assert!(check_app("Notes").unwrap_err().contains("lowercase"));
        assert!(!valid_app("dev~notes"), "a bare name never holds the separator");
    }
}
