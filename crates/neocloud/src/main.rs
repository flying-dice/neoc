//! `neocloud`: one binary that is a whole `NeoCloud`. `neocloud serve` runs a node (with an embedded Postgres when no
//! database is given, or as one of many identical nodes sharing a Postgres); `neocloud dev` runs a local node and
//! redeploys app directories on save; the other commands talk to a node's control API.
//!
//! Every node is identical: it serves the control API, MCP, the console and every app, loads apps lazily from the
//! platform store, consumes queues and runs cron. Nodes share nothing but Postgres, so they can be added or lost at any
//! time.

// The debug binary links every VM and adapter crate, so Apple's linker warns its unwind table is large; it is not about
// this code, and the release profile is unaffected.
#![allow(linker_messages)]

mod assets;
mod cli;
mod client;
mod config;
mod dev;
#[cfg(feature = "embedded-postgres")]
mod embedded;
mod init;
mod install;
mod package;
mod remote;
mod terminal;

use axum::serve::ListenerExt as _;
use neocloud_domain::sealed::Sealer;
use neocloud_ports::{CachePort, QueuePort};
use neocloud_runtime::{Runtime, workers};
use neocloud_sandbox::Platform;
use neocloud_source::{Catalog, Providers, http_client};
use neocloud_store::Store;
use std::sync::Arc;
use tokio::sync::oneshot;

fn main() -> anyhow::Result<()> {
    let cli = cli::Cli::parse_with_default();
    let filter = match &cli.command {
        cli::Command::Serve(_) => "info,sqlx=warn",
        // `dev` prints its own lines (deploys, app logs); the node's own log is for problems only
        cli::Command::Dev { .. } => "warn,sqlx=warn,neocloud::embedded=info",
        _ => "warn",
    };
    let traces = neoc_diagnostics::install_cloud(filter)?;
    // every thread that polls a VM must have the stack the engine needs
    let mut runtime = tokio::runtime::Builder::new_multi_thread();
    runtime.enable_all().thread_stack_size(neoc_vm::VM_THREAD_STACK);
    if matches!(&cli.command, cli::Command::Serve(_) | cli::Command::Dev { .. }) {
        // Give sockets and timers a turn even when CPU-bound Luau keeps runnable tasks queued.
        runtime.event_interval(4);
    }
    let async_runtime = runtime.build()?;
    let result = async_runtime.block_on(async { tokio::spawn(cli::run(cli)).await? });
    if let Some(provider) = traces
        && let Err(error) = provider.shutdown()
    {
        tracing::warn!(%error, "could not flush runtime traces");
    }
    result
}

/// Run one node until Ctrl-C or SIGTERM. `ready` gets the bound address once it is listening.
async fn serve(cfg: config::Config, ready: Option<oneshot::Sender<String>>) -> anyhow::Result<()> {
    let sealer = Sealer::new(cfg.cluster_key.as_deref())?;
    if !sealer.is_encrypting() {
        tracing::warn!(
            "NO CLUSTER KEY (NEOCLOUD_CLUSTER_KEY): secrets and source tokens are stored UNENCRYPTED in the database. Give every node the same key"
        );
    }
    if cfg.api.token.is_none() && !is_loopback(&cfg.listen) {
        tracing::warn!(
            "no API token (NEOCLOUD_API_TOKEN): the control API and MCP accept unauthenticated requests"
        );
    }
    // a cluster shares one Postgres; a single node may run its own
    #[cfg(feature = "embedded-postgres")]
    let mut embedded = None;
    let database_url = match &cfg.database_url {
        Some(url) => url.clone(),
        #[cfg(feature = "embedded-postgres")]
        None => {
            let (server, url) = embedded::EmbeddedPostgres::start(&cfg.data_dir).await?;
            embedded = Some(server);
            url
        }
        #[cfg(not(feature = "embedded-postgres"))]
        None => anyhow::bail!("--database-url is required (this build has no embedded Postgres)"),
    };
    let result = run_node(cfg, sealer, &database_url, ready).await;
    #[cfg(feature = "embedded-postgres")]
    if let Some(server) = embedded {
        server.stop().await;
    }
    result
}

async fn run_node(
    cfg: config::Config,
    sealer: Sealer,
    database_url: &str,
    ready: Option<oneshot::Sender<String>>,
) -> anyhow::Result<()> {
    let store = Store::connect(database_url, sealer).await?;
    let (telemetry_tx, telemetry_rx) = tokio::sync::mpsc::channel(256);
    let logs = store.start_logs(telemetry_tx);

    // Adapters, chosen by config: Postgres for every port unless a backing service is configured.
    let cache: Arc<dyn CachePort> = match &cfg.valkey_url {
        Some(url) => Arc::new(neocloud_adapter_valkey::ValkeyCache::connect(url).await?),
        None => Arc::new(store.cache()),
    };
    let queue: Arc<dyn QueuePort> = match &cfg.kafka_brokers {
        Some(brokers) => Arc::new(
            neocloud_adapter_kafka::KafkaQueue::connect(
                brokers,
                cfg.kafka_partitions,
                &cfg.settings.node,
                Arc::new(store.clone()),
            )
            .await?,
        ),
        None => Arc::new(store.queue()),
    };
    let providers = Providers::standard(&http_client());
    let sources: Vec<String> = providers.all().map(|provider| provider.title().to_lowercase()).collect();
    let adapters = serde_json::json!({
        "store": if cfg.database_url.is_some() { "postgres" } else { "embedded postgres" },
        "kv": "postgres",
        "sql": "postgres",
        "cache": cache.name(),
        "queue": queue.name(),
        "secrets": "postgres",
        "bundles": "postgres",
        "source": sources,
        "telemetry": ["postgres"],
    });
    let platform = Arc::new(Platform {
        node: cfg.settings.node.clone(),
        kv: Arc::new(store.kv()),
        queue,
        cache,
        sql: Arc::new(store.sql()),
        logs,
        call_budget: cfg.settings.call_budget,
        vm_memory_bytes: cfg.settings.vm_memory_bytes,
        adapters,
        adapter_validator: Arc::new(neocloud_adapter_telemetry::LuauValidator),
        native: Arc::new(neocloud_sandbox::native::NativeModules::from_env()),
    });
    neocloud_adapter_telemetry::start(
        Arc::new(store.clone()),
        platform.node.clone(),
        std::env::var("NEOCLOUD_TELEMETRY_STDOUT").is_ok_and(|v| v == "1"),
        telemetry_rx,
    );
    let listen = cfg.listen.clone();
    let node = cfg.settings.node.clone();
    // the namespaces' listeners are bound first, so a deploy's preview names the port each one got
    let namespaces = bind_namespaces(&cfg.namespace_listen).await?;
    let mut settings = cfg.settings;
    for ((namespace, bound), config::NamespaceListen { url, .. }) in
        namespaces.iter().zip(&cfg.namespace_listen)
    {
        let listener =
            neocloud_runtime::NamespaceListener { port: bound.local_addr()?.port(), url: url.clone() };
        settings.namespace_listen.insert(namespace.clone(), listener);
    }
    let node_runtime = Arc::new(Runtime::new(settings, store, platform));
    workers::spawn_all(&node_runtime);
    let catalog = Arc::new(Catalog::new(node_runtime.clone(), providers, cfg.source_poll));
    tokio::spawn(neocloud_source::catalog::poll(catalog.clone()));

    let listener = tokio::net::TcpListener::bind(&listen).await?;
    let address = listener.local_addr()?.to_string();
    // one Ctrl-C or SIGTERM stops every listener
    let (stop, stopping) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        shutdown().await;
        let _ = stop.send(true);
    });
    let draining = serve_namespaces(namespaces, &node_runtime, &stopping);
    tracing::info!(%node, listen = %address, version = env!("CARGO_PKG_VERSION"), "neocloud node ready");
    if let Some(ready) = ready {
        let _ = ready.send(address);
    }
    let served = axum::serve(
        nodelay(listener),
        neocloud_api::router(node_runtime, catalog, Arc::new(assets::Embedded), cfg.api),
    )
    .with_graceful_shutdown(stopped(stopping))
    .await;
    // every listener drains its requests in flight before the node (and its embedded database) stops
    for listener in draining {
        if let Err(error) = listener.await {
            tracing::error!(%error, "a namespace's listener failed while draining");
        }
    }
    Ok(served?)
}

/// Resolves once a stop is signalled.
async fn stopped(mut stopping: tokio::sync::watch::Receiver<bool>) {
    let _ = stopping.wait_for(|stop| *stop).await;
}

/// Bind each namespace's own listener, each namespace at most once.
async fn bind_namespaces(
    listeners: &[config::NamespaceListen],
) -> anyhow::Result<Vec<(String, tokio::net::TcpListener)>> {
    let mut bound: Vec<(String, tokio::net::TcpListener)> = Vec::new();
    for config::NamespaceListen { namespace, listen, .. } in listeners {
        anyhow::ensure!(
            bound.iter().all(|(other, _)| other != namespace),
            "the namespace {namespace} is given two listeners"
        );
        let listener = tokio::net::TcpListener::bind(listen)
            .await
            // the address isn't repeated: a mistaken setting may hold a credential
            .map_err(|error| {
                anyhow::anyhow!("the {namespace} namespace's listener can't bind its address: {error}")
            })?;
        tracing::info!(%namespace, listen = %listener.local_addr()?, "serving a namespace's apps");
        bound.push((namespace.clone(), listener));
    }
    Ok(bound)
}

/// Serve each namespace's apps on its own listener until a stop is signalled. Each handle finishes once its listener
/// has drained the requests in flight.
fn serve_namespaces(
    namespaces: Vec<(String, tokio::net::TcpListener)>,
    runtime: &Arc<Runtime>,
    stopping: &tokio::sync::watch::Receiver<bool>,
) -> Vec<tokio::task::JoinHandle<()>> {
    namespaces
        .into_iter()
        .map(|(namespace, listener)| {
            let router = neocloud_api::namespace_router(runtime.clone(), &namespace);
            let served =
                axum::serve(nodelay(listener), router).with_graceful_shutdown(stopped(stopping.clone()));
            tokio::spawn(async move {
                if let Err(error) = served.await {
                    tracing::error!(%namespace, %error, "a namespace's listener stopped");
                }
            })
        })
        .collect()
}

/// A listener whose connections send small writes at once (an app's answers are often one write).
fn nodelay(
    listener: tokio::net::TcpListener,
) -> impl axum::serve::Listener<Io = tokio::net::TcpStream, Addr = std::net::SocketAddr> {
    listener.tap_io(|socket| {
        if let Err(error) = socket.set_nodelay(true) {
            tracing::debug!(%error, "could not enable TCP_NODELAY");
        }
    })
}

fn is_loopback(listen: &str) -> bool {
    listen.parse::<std::net::SocketAddr>().is_ok_and(|a| a.ip().is_loopback())
        || listen.starts_with("localhost:")
}

/// Ctrl-C or SIGTERM (what `docker stop` sends).
async fn shutdown() {
    #[cfg(unix)]
    {
        let Ok(mut terminate) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        else {
            return std::future::pending().await;
        };
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down");
}
