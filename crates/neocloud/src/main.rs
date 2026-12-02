//! `neocloud`: one binary that is a whole NeoCloud. `neocloud serve` runs a node (with an embedded Postgres when no
//! database is given, or as one of many identical nodes sharing a Postgres); `neocloud dev` runs a local node and
//! redeploys app directories on save; the other commands talk to a node's control API.
//!
//! Every node is identical: it serves the control API, MCP, the console and every app, loads apps lazily from the
//! platform store, consumes queues and runs cron. Nodes share nothing but Postgres, so they can be added or lost at any
//! time.

mod api;
mod assets;
mod bundle;
mod cache;
mod cli;
mod config;
mod cron;
#[cfg(feature = "embedded-postgres")]
mod embedded;
mod kafka;
mod logs;
mod mcp;
mod modules;
mod ports;
mod runtime;
mod sealed;
mod sql;
mod store;
mod telemetry;
mod vm;
mod workers;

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
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| filter.into()))
        .with_writer(std::io::stderr)
        .init();
    // every thread that polls a VM must have the stack the engine needs
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(neoc_vm::VM_THREAD_STACK)
        .build()?;
    runtime.block_on(async { tokio::spawn(cli::run(cli)).await? })
}

/// Run one node until Ctrl-C or SIGTERM. `ready` gets the bound address once it is listening.
pub async fn serve(cfg: config::Config, ready: Option<oneshot::Sender<String>>) -> anyhow::Result<()> {
    let sealer = sealed::Sealer::new(cfg.cluster_key.as_deref())?;
    if !sealer.is_encrypting() && !is_loopback(&cfg.listen) {
        tracing::warn!("no cluster key (NEOCLOUD_CLUSTER_KEY): secrets are stored unencrypted");
    }
    if cfg.api_token.is_none() && !is_loopback(&cfg.listen) {
        tracing::warn!("no API token (NEOCLOUD_API_TOKEN): the control API and MCP accept unauthenticated requests");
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
    sealer: sealed::Sealer,
    database_url: &str,
    ready: Option<oneshot::Sender<String>>,
) -> anyhow::Result<()> {
    let store = store::Store::connect(database_url, sealer).await?;
    let (telemetry_tx, telemetry_rx) = tokio::sync::mpsc::channel(256);
    let logs = logs::Logs::start(store.pool.clone(), telemetry_tx);

    // Adapters, chosen by config: Postgres for every port unless a backing service is configured.
    let cache: Arc<dyn cache::CachePort> = match &cfg.valkey_url {
        Some(url) => Arc::new(cache::ValkeyCache::connect(url).await?),
        None => Arc::new(cache::PostgresCache(store.pool.clone())),
    };
    let queue: Arc<dyn ports::QueuePort> = match &cfg.kafka_brokers {
        Some(brokers) => Arc::new(kafka::KafkaQueue::connect(brokers, cfg.kafka_partitions, &cfg.node, store.pool.clone()).await?),
        None => Arc::new(ports::PostgresQueue(store.pool.clone())),
    };
    let adapters = serde_json::json!({
        "store": if cfg.database_url.is_some() { "postgres" } else { "embedded postgres" },
        "kv": "postgres",
        "sql": "postgres",
        "cache": cache.name(),
        "queue": queue.name(),
        "secrets": "postgres",
        "bundles": "postgres",
        "telemetry": ["postgres"],
    });
    let platform = Arc::new(vm::Platform {
        node: cfg.node.clone(),
        kv: Arc::new(ports::PostgresKv(store.pool.clone())),
        queue,
        cache,
        sql: Arc::new(sql::PostgresSql::new(store.pool.clone())),
        logs,
        call_budget: cfg.call_budget,
        vm_memory_bytes: cfg.vm_memory_bytes,
        adapters,
    });
    telemetry::start(store.clone(), platform.clone(), telemetry_rx);
    let listen = cfg.listen.clone();
    let node = cfg.node.clone();
    let runtime = Arc::new(runtime::Runtime::new(cfg, store, platform));
    workers::spawn_all(&runtime);

    let listener = tokio::net::TcpListener::bind(&listen).await?;
    let address = listener.local_addr()?.to_string();
    tracing::info!(%node, listen = %address, version = env!("CARGO_PKG_VERSION"), "neocloud node ready");
    if let Some(ready) = ready {
        let _ = ready.send(address);
    }
    axum::serve(listener, api::router(runtime)).with_graceful_shutdown(shutdown()).await?;
    Ok(())
}

fn is_loopback(listen: &str) -> bool {
    listen.parse::<std::net::SocketAddr>().is_ok_and(|a| a.ip().is_loopback()) || listen.starts_with("localhost:")
}

/// Ctrl-C or SIGTERM (what `docker stop` sends).
pub async fn shutdown() {
    #[cfg(unix)]
    {
        let mut terminate = match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(signal) => signal,
            Err(_) => return std::future::pending().await,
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
