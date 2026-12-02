//! The command line: `serve` and `dev` run a node; `init` writes an app from a template; `deploy`, `apps`, `logs`,
//! `secret` and `rollback` talk to a node's control API (`--url`/`NEOCLOUD_URL`, `--token`/`NEOCLOUD_TOKEN`).
//!
//! An app is a directory: its `.luau` modules, everything under `public/` (served as static files), and an optional
//! `neocloud.json` with `app` (the name; the directory's name otherwise), `entry`, `vars`, `crons` and `queues`.

#![allow(clippy::print_stdout, clippy::print_stderr)]

use crate::{
    assets,
    bundle::valid_app,
    config::{Config, NodeArgs},
};
use anyhow::{Context as _, bail};
use clap::{Parser, Subcommand};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    io::{IsTerminal as _, Read as _},
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Parser, Debug)]
#[command(
    name = "neocloud",
    version,
    about = "Hot-deploy Luau apps onto the neoc VM: one binary from a laptop to a multi-node cluster",
    after_help = "Run with no command to serve a node. Start an app with `neocloud init my-app && neocloud dev my-app`."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Run a node: the console, control API, MCP and every app (the default command)
    Serve(NodeArgs),
    /// Run a local node (embedded Postgres in ./.neocloud), deploy app directories and redeploy them on every save
    Dev {
        #[command(flatten)]
        node: NodeArgs,
        /// App directories [default: the current directory, when it holds a main.luau]
        dirs: Vec<PathBuf>,
    },
    /// Write a new app directory from a template
    Init {
        /// The directory to create; its name is the app's name
        dir: PathBuf,
        /// The template (an example bundled in the binary)
        #[arg(short, long, default_value = "hello")]
        template: String,
        /// Write into a directory that already has files
        #[arg(long)]
        force: bool,
    },
    /// Deploy an app directory and make it live on every node
    Deploy {
        /// The app directory [default: the current directory]
        dir: Option<PathBuf>,
        /// A label for this revision
        #[arg(short, long, default_value = "deploy")]
        label: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// List the apps and their live revisions
    Apps {
        #[command(flatten)]
        remote: Remote,
    },
    /// Print an app's logs
    Logs {
        app: String,
        /// Keep printing new lines
        #[arg(short, long)]
        follow: bool,
        #[command(flatten)]
        remote: Remote,
    },
    /// Manage an app's secrets (write-only: values are never read back)
    Secret {
        #[command(subcommand)]
        action: SecretAction,
    },
    /// Make an earlier revision live again
    Rollback {
        app: String,
        revision: String,
        #[command(flatten)]
        remote: Remote,
    },
}

#[derive(Subcommand, Debug)]
pub enum SecretAction {
    /// Set a secret (the value from the argument, or from stdin)
    Set {
        app: String,
        name: String,
        value: Option<String>,
        #[command(flatten)]
        remote: Remote,
    },
    /// List the secret names
    List {
        app: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// Delete a secret
    Delete {
        app: String,
        name: String,
        #[command(flatten)]
        remote: Remote,
    },
}

#[derive(clap::Args, Debug, Clone)]
pub struct Remote {
    /// The node (or load balancer) to talk to
    #[arg(long, env = "NEOCLOUD_URL", default_value = "http://127.0.0.1:8080")]
    pub url: String,
    /// The control API token
    #[arg(long, env = "NEOCLOUD_TOKEN", hide_env_values = true)]
    pub token: Option<String>,
}

impl Cli {
    /// `neocloud` alone, or followed only by flags, means `neocloud serve`.
    pub fn parse_with_default() -> Self {
        let mut args: Vec<String> = std::env::args().collect();
        let first = args.get(1).map(String::as_str);
        let is_flag_for_serve = first.is_some_and(|a| a.starts_with("--") && !matches!(a, "--help" | "--version"));
        if first.is_none() || is_flag_for_serve {
            args.insert(1, "serve".to_owned());
        }
        Self::parse_from(args)
    }
}

pub async fn run(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        Command::Serve(node) => crate::serve(Config::from_args(node), None).await,
        Command::Dev { node, dirs } => dev(node, dirs).await,
        Command::Init { dir, template, force } => init(&dir, &template, force),
        Command::Deploy { dir, label, remote } => {
            let dir = dir.unwrap_or_else(|| PathBuf::from("."));
            let client = Client::new(&remote);
            let deployed = client.deploy(&dir, &label).await?;
            println!("{} {} is live as {}", paint("32", "✓"), deployed.app, deployed.revision);
            println!("  {}/apps/{}/", remote.url.trim_end_matches('/'), deployed.app);
            Ok(())
        }
        Command::Apps { remote } => apps(&Client::new(&remote)).await,
        Command::Logs { app, follow, remote } => logs(&Client::new(&remote), &app, follow).await,
        Command::Secret { action } => secret(action).await,
        Command::Rollback { app, revision, remote } => {
            Client::new(&remote).send("POST", &format!("/api/apps/{app}/rollback"), Some(json!({ "revision": revision }))).await?;
            println!("{} {app} is live as {revision}", paint("32", "✓"));
            Ok(())
        }
    }
}

// ---- dev ---------------------------------------------------------------------------------------------------------

async fn dev(mut node: NodeArgs, mut dirs: Vec<PathBuf>) -> anyhow::Result<()> {
    if dirs.is_empty() && Path::new("main.luau").exists() {
        dirs.push(PathBuf::from("."));
    }
    let dirs: Vec<PathBuf> = dirs.iter().map(|d| d.canonicalize().with_context(|| format!("no directory {}", d.display()))).collect::<Result<_, _>>()?;
    node.data_dir.get_or_insert_with(|| PathBuf::from(".neocloud"));
    node.node.get_or_insert_with(|| "local".to_owned());
    let cfg = Config::from_args(node);
    let token = cfg.api_token.clone();

    println!("{}  {}", paint("1;35", "NeoCloud"), paint("2", concat!("v", env!("CARGO_PKG_VERSION"), " · dev")));
    if cfg.database_url.is_none() {
        println!("{}", paint("2", "  starting the embedded Postgres (the first run downloads it)…"));
    }
    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
    let mut node_task = tokio::spawn(crate::serve(cfg, Some(ready_tx)));
    let address = tokio::select! {
        address = ready_rx => address.context("the node stopped before it was ready")?,
        result = &mut node_task => { result??; bail!("the node stopped before it was ready") }
    };
    let base = format!("http://{address}");
    let client = Client { base: base.clone(), token, http: reqwest::Client::new() };
    println!("  {}  {base}/console/", paint("2", "console"));
    println!("  {}      {base}/mcp", paint("2", "mcp"));

    let mut apps: HashMap<PathBuf, String> = HashMap::new();
    for dir in &dirs {
        match client.deploy(dir, "dev").await {
            Ok(deployed) => {
                println!("  {}  {base}/apps/{}/  {}", paint("32", &format!("{:<7}", deployed.app)), deployed.app, paint("2", &deployed.revision));
                apps.insert(dir.clone(), deployed.app);
            }
            Err(error) => println!("  {} {}: {error:#}", paint("31", "✗"), dir.display()),
        }
    }
    if dirs.is_empty() {
        println!("{}", paint("2", "  no app directories: `neocloud dev <dir>` deploys and watches one"));
    } else {
        println!("{}", paint("2", "  watching for changes · Ctrl-C to stop"));
    }

    // redeploy on save
    let (changes_tx, mut changes_rx) = tokio::sync::mpsc::unbounded_channel::<PathBuf>();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if let Ok(event) = event
            && !matches!(event.kind, notify::EventKind::Access(_))
        {
            for path in event.paths {
                let _ = changes_tx.send(path);
            }
        }
    })?;
    for dir in &dirs {
        notify::Watcher::watch(&mut watcher, dir, notify::RecursiveMode::Recursive)?;
    }
    let watch_client = client.clone();
    let watched = dirs.clone();
    let names = apps.clone();
    tokio::spawn(async move {
        let _watcher = watcher;
        while let Some(first) = changes_rx.recv().await {
            // let a burst of writes (an editor's save) settle, then redeploy each app it touched once
            let mut touched = vec![first];
            tokio::time::sleep(Duration::from_millis(150)).await;
            while let Ok(more) = changes_rx.try_recv() {
                touched.push(more);
            }
            let mut dirs: Vec<&PathBuf> = watched.iter().filter(|dir| touched.iter().any(|p| p.starts_with(dir) && is_app_file(dir, p))).collect();
            dirs.dedup();
            for dir in dirs {
                let name = names.get(dir).cloned().unwrap_or_else(|| dir.display().to_string());
                match watch_client.deploy(dir, "dev").await {
                    Ok(deployed) => println!("{} {} redeployed  {}", stamp(), paint("32", &deployed.app), paint("2", &deployed.revision)),
                    Err(error) => println!("{} {} {name}: {error:#}", stamp(), paint("31", "✗")),
                }
            }
        }
    });

    // tail every app's logs into the terminal
    let tail_client = client.clone();
    let names: Vec<String> = apps.into_values().collect();
    tokio::spawn(async move {
        let mut after: HashMap<String, i64> = HashMap::new();
        for app in &names {
            // start from now: only lines written after `dev` began
            let latest = tail_client.log_lines(app, 0, 1).await.ok().and_then(|lines| lines.last().and_then(|l| l["id"].as_i64()));
            after.insert(app.clone(), latest.unwrap_or(0));
        }
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            for app in &names {
                let since = after.get(app).copied().unwrap_or(0);
                if let Ok(lines) = tail_client.log_lines(app, since, 200).await {
                    for line in &lines {
                        print_line(Some(app), line);
                        if let Some(id) = line["id"].as_i64() {
                            after.insert(app.clone(), id);
                        }
                    }
                }
            }
        }
    });

    node_task.await?
}

fn is_app_file(dir: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(dir) else { return false };
    let text = relative.to_string_lossy();
    !text.starts_with(".neocloud") && !text.split('/').any(|part| part.starts_with('.') || part == "node_modules")
}

// ---- init --------------------------------------------------------------------------------------------------------

fn init(dir: &Path, template: &str, force: bool) -> anyhow::Result<()> {
    let files = assets::template(template);
    if files.is_empty() {
        bail!("no template `{template}`: use one of {}", assets::template_names().join(", "));
    }
    let name = dir.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !valid_app(&name) {
        bail!("`{name}` can't be an app name: use lowercase letters, digits and inner hyphens");
    }
    if dir.exists() && std::fs::read_dir(dir)?.next().is_some() && !force {
        bail!("{} already has files (use --force to write into it)", dir.display());
    }
    for (path, bytes) in files {
        let target = dir.join(&path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if path == "neocloud.json" {
            // the app takes the directory's name
            let mut settings: Map<String, Value> = serde_json::from_slice(&bytes).unwrap_or_default();
            settings.insert("app".to_owned(), json!(name));
            std::fs::write(&target, serde_json::to_string_pretty(&settings)? + "\n")?;
        } else {
            std::fs::write(&target, bytes)?;
        }
    }
    if !dir.join("neocloud.json").exists() {
        std::fs::write(dir.join("neocloud.json"), serde_json::to_string_pretty(&json!({ "app": name }))? + "\n")?;
    }
    println!("{} created {} from the {template} template", paint("32", "✓"), dir.display());
    println!("  neocloud dev {}", dir.display());
    Ok(())
}

// ---- the control API ---------------------------------------------------------------------------------------------

#[derive(Clone)]
struct Client {
    base: String,
    token: Option<String>,
    http: reqwest::Client,
}

struct Deployed {
    app: String,
    revision: String,
}

impl Client {
    fn new(remote: &Remote) -> Self {
        Self { base: remote.url.trim_end_matches('/').to_owned(), token: remote.token.clone(), http: reqwest::Client::new() }
    }

    async fn send(&self, method: &str, path: &str, body: Option<Value>) -> anyhow::Result<Value> {
        let method = reqwest::Method::from_bytes(method.as_bytes())?;
        let mut request = self.http.request(method, format!("{}{path}", self.base));
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.with_context(|| format!("no NeoCloud node answered at {}", self.base))?;
        let status = response.status();
        let text = response.text().await?;
        let value: Value = if text.is_empty() { Value::Null } else { serde_json::from_str(&text).unwrap_or(Value::String(text)) };
        if !status.is_success() {
            let message = value["error"].as_str().map_or_else(|| value.to_string(), str::to_owned);
            if status == reqwest::StatusCode::UNAUTHORIZED {
                bail!("{message} — pass --token or set NEOCLOUD_TOKEN");
            }
            bail!("{message} ({status})");
        }
        Ok(value)
    }

    async fn deploy(&self, dir: &Path, label: &str) -> anyhow::Result<Deployed> {
        let (app, mut body) = read_app(dir)?;
        body.insert("label".to_owned(), json!(label));
        let result = self.send("POST", &format!("/api/apps/{app}/deployments"), Some(Value::Object(body))).await?;
        let revision = result["revision"].as_str().unwrap_or_default().to_owned();
        Ok(Deployed { app, revision })
    }

    async fn log_lines(&self, app: &str, after: i64, limit: i64) -> anyhow::Result<Vec<Value>> {
        let result = self.send("GET", &format!("/api/apps/{app}/logs?after={after}&limit={limit}"), None).await?;
        Ok(result["lines"].as_array().cloned().unwrap_or_default())
    }
}

/// An app directory as a deployment body: `.luau` modules and `public/` files, plus `neocloud.json`'s settings.
fn read_app(dir: &Path) -> anyhow::Result<(String, Map<String, Value>)> {
    let config_path = dir.join("neocloud.json");
    let mut settings: Map<String, Value> = if config_path.exists() {
        serde_json::from_str(&std::fs::read_to_string(&config_path)?).with_context(|| format!("{} is not valid JSON", config_path.display()))?
    } else {
        Map::new()
    };
    let name = match settings.remove("app") {
        Some(Value::String(name)) => name,
        _ => dir
            .canonicalize()?
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default(),
    };
    if !valid_app(&name) {
        bail!("`{name}` can't be an app name: set \"app\" in neocloud.json (lowercase letters, digits, inner hyphens)");
    }
    let mut files = BTreeMap::new();
    collect(dir, dir, &mut files)?;
    let entry = settings.get("entry").and_then(Value::as_str).unwrap_or("main.luau").to_owned();
    if !files.contains_key(&entry) {
        bail!("{} has no {entry}", dir.display());
    }
    settings.insert("files".to_owned(), json!(files));
    Ok((name, settings))
}

fn collect(root: &Path, dir: &Path, files: &mut BTreeMap<String, String>) -> anyhow::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "node_modules" {
            continue;
        }
        let relative = path.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
        if entry.file_type()?.is_dir() {
            collect(root, &path, files)?;
        } else if relative.ends_with(".luau") || relative.starts_with("public/") {
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    files.insert(relative, text);
                }
                Err(_) => eprintln!("{} skipped {relative}: only text files can be deployed", paint("33", "!")),
            }
        }
    }
    Ok(())
}

async fn apps(client: &Client) -> anyhow::Result<()> {
    let result = client.send("GET", "/api/projects", None).await?;
    let projects = result["projects"].as_array().cloned().unwrap_or_default();
    if projects.is_empty() {
        println!("no apps yet: `neocloud deploy <dir>`");
    }
    for project in projects {
        let name = project["name"].as_str().unwrap_or_default();
        let revision = project["revision"].as_str().unwrap_or("not deployed");
        let label = project["label"].as_str().unwrap_or_default();
        println!("{:<24} {}  {}", paint("1", name), revision, paint("2", label));
    }
    Ok(())
}

async fn logs(client: &Client, app: &str, follow: bool) -> anyhow::Result<()> {
    let mut after = 0;
    loop {
        for line in client.log_lines(app, after, 200).await? {
            print_line(None, &line);
            after = line["id"].as_i64().unwrap_or(after);
        }
        if !follow {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
}

async fn secret(action: SecretAction) -> anyhow::Result<()> {
    match action {
        SecretAction::Set { app, name, value, remote } => {
            let value = match value {
                Some(value) => value,
                None => {
                    let mut value = String::new();
                    std::io::stdin().read_to_string(&mut value)?;
                    value.trim_end_matches(['\n', '\r']).to_owned()
                }
            };
            Client::new(&remote).send("PUT", &format!("/api/apps/{app}/secrets/{name}"), Some(json!({ "value": value }))).await?;
            println!("{} set {name} on {app}", paint("32", "✓"));
        }
        SecretAction::List { app, remote } => {
            let result = Client::new(&remote).send("GET", &format!("/api/apps/{app}/secrets"), None).await?;
            for name in result["secrets"].as_array().into_iter().flatten() {
                println!("{}", name.as_str().unwrap_or_default());
            }
        }
        SecretAction::Delete { app, name, remote } => {
            Client::new(&remote).send("DELETE", &format!("/api/apps/{app}/secrets/{name}"), None).await?;
            println!("{} deleted {name} from {app}", paint("32", "✓"));
        }
    }
    Ok(())
}

// ---- output ------------------------------------------------------------------------------------------------------

fn paint(code: &str, text: &str) -> String {
    if std::io::stdout().is_terminal() { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_owned() }
}

fn stamp() -> String {
    let now = jiff::ZonedDateTime::now();
    paint("2", &now.strftime("%H:%M:%S").to_string())
}

fn print_line(app: Option<&str>, line: &Value) {
    let level = line["level"].as_str().unwrap_or("info");
    let color = match level {
        "error" => "31",
        "warn" => "33",
        "debug" | "trace" => "2",
        _ => "36",
    };
    let at = line["at"]
        .as_f64()
        .and_then(|secs| jiff::Timestamp::from_millisecond(secs_to_ms(secs)).ok())
        .map(|t| t.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%H:%M:%S").to_string())
        .unwrap_or_default();
    let message = line["message"].as_str().unwrap_or_default();
    let prefix = app.map(|a| format!("{} ", paint("35", a))).unwrap_or_default();
    println!("{} {prefix}{} {message}", paint("2", &at), paint(color, &format!("{level:<5}")));
}

#[allow(clippy::cast_possible_truncation)]
fn secs_to_ms(secs: f64) -> i64 {
    (secs * 1000.0) as i64
}
