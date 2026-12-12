//! `neocloud dev`: boot a local node, deploy app directories, redeploy each on save and tail their logs.

#![allow(clippy::print_stdout)]

use crate::{
    client::{Client, Deployed, Grant},
    config::{Config, NodeArgs},
    package::is_app_file,
    terminal::{paint, print_line, stamp},
};
use anyhow::{Context as _, bail};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{sync::mpsc, task::JoinHandle};

/// How long a burst of writes (an editor's save) may go on before the touched apps are redeployed.
const SETTLE: Duration = Duration::from_millis(150);
/// How often the tail asks for new log lines.
const TAIL_EVERY: Duration = Duration::from_millis(500);

/// The app directories deployed, by directory: the name each app has.
type Names = HashMap<PathBuf, String>;

pub async fn run(mut args: NodeArgs, mut dirs: Vec<PathBuf>) -> anyhow::Result<()> {
    if dirs.is_empty() && Path::new("main.luau").exists() {
        dirs.push(PathBuf::from("."));
    }
    let dirs: Vec<PathBuf> = dirs
        .iter()
        .map(|d| d.canonicalize().with_context(|| format!("no directory {}", d.display())))
        .collect::<Result<_, _>>()?;
    args.data_dir.get_or_insert_with(|| PathBuf::from(".neocloud"));
    args.node.get_or_insert_with(|| "local".to_owned());
    let cfg = Config::from_args(args)?;
    let token = cfg.api.token.clone();

    let (base, mut node_task) = boot_node(cfg).await?;
    let client = Client::new(&base, token);
    let names = deploy_all(&client, &base, &dirs).await;
    if dirs.is_empty() {
        println!("{}", paint("2", "  no app directories: `neocloud dev <dir>` deploys and watches one"));
    } else {
        println!("{}", paint("2", "  watching for changes · Ctrl-C to stop"));
    }
    watch_and_redeploy(&client, dirs, names.clone())?;
    tail_logs(&client, names.into_values().collect());
    (&mut node_task).await?
}

/// Start the node in the background and wait until it listens: its address as a base URL, and the node's task.
async fn boot_node(cfg: Config) -> anyhow::Result<(String, JoinHandle<anyhow::Result<()>>)> {
    println!(
        "{}  {}",
        paint("1;35", "NeoCloud"),
        paint("2", concat!("v", env!("CARGO_PKG_VERSION"), " · dev"))
    );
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
    println!("  {}  {base}/console/", paint("2", "console"));
    println!("  {}      {base}/mcp", paint("2", "mcp"));
    Ok((base, node_task))
}

/// Deploy every directory once, printing where each app is served. A directory that fails is reported and skipped.
async fn deploy_all(client: &Client, base: &str, dirs: &[PathBuf]) -> Names {
    let mut names = Names::new();
    for dir in dirs {
        match client.deploy(dir, "dev", Grant::Declared("dev"), None).await {
            Ok(deployed) => {
                println!(
                    "  {}  {base}/apps/{}/  {}",
                    paint("32", &format!("{:<7}", deployed.app)),
                    deployed.app,
                    paint("2", &deployed.revision)
                );
                println!("{}", paint("2", &granted_line(&deployed)));
                names.insert(dir.clone(), deployed.app);
            }
            Err(error) => println!("  {} {}: {error:#}", paint("31", "✗"), dir.display()),
        }
    }
    names
}

/// What `dev` granted the app: dev mode grants every module the app declares, and says so.
fn granted_line(deployed: &Deployed) -> String {
    if deployed.granted.is_empty() {
        "          granted nothing (the app declares no modules)".to_owned()
    } else {
        format!("          granted (dev mode grants what the app declares): {}", deployed.granted.join(", "))
    }
}

/// Watch the directories and redeploy each app a save touched (once per burst of writes).
fn watch_and_redeploy(client: &Client, dirs: Vec<PathBuf>, names: Names) -> anyhow::Result<()> {
    let (changes_tx, mut changes_rx) = mpsc::unbounded_channel::<PathBuf>();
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
    let client = client.clone();
    tokio::spawn(async move {
        let _watcher = watcher;
        while let Some(first) = changes_rx.recv().await {
            let mut touched = vec![first];
            tokio::time::sleep(SETTLE).await;
            while let Ok(more) = changes_rx.try_recv() {
                touched.push(more);
            }
            for dir in dirs.iter().filter(|dir| touched.iter().any(|p| is_app_file(dir, p))) {
                let name = names.get(dir).cloned().unwrap_or_else(|| dir.display().to_string());
                match client.deploy(dir, "dev", Grant::Declared("dev"), None).await {
                    Ok(deployed) => {
                        println!(
                            "{} {} redeployed  {}",
                            stamp(),
                            paint("32", &deployed.app),
                            paint("2", &deployed.revision)
                        );
                        println!("{}", paint("2", &granted_line(&deployed)));
                    }
                    Err(error) => println!("{} {} {name}: {error:#}", stamp(), paint("31", "✗")),
                }
            }
        }
    });
    Ok(())
}

/// Print every app's new log lines into the terminal, starting from now.
fn tail_logs(client: &Client, apps: Vec<String>) {
    let client = client.clone();
    tokio::spawn(async move {
        let mut after: HashMap<String, i64> = HashMap::new();
        for app in &apps {
            let latest = client
                .log_lines(app, 0, 1)
                .await
                .ok()
                .and_then(|lines| lines.last().and_then(|l| l["id"].as_i64()));
            after.insert(app.clone(), latest.unwrap_or(0));
        }
        loop {
            tokio::time::sleep(TAIL_EVERY).await;
            for app in &apps {
                let since = after.get(app).copied().unwrap_or(0);
                if let Ok(lines) = client.log_lines(app, since, 200).await {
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
}
