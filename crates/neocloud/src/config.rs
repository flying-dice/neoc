//! Node settings: every flag of `neocloud serve` (and `neocloud dev`) also reads its `NEOCLOUD_*` environment
//! variable, so a container is configured with env and a laptop with flags. Optional backing services switch ports to
//! other adapters: `--valkey-url` moves `cache` onto Valkey, `--kafka-brokers` moves `queue` onto Kafka. With no
//! `--database-url` the node runs an embedded Postgres (one node).

use neocloud_api::ApiSettings;
use neocloud_runtime::Settings;
use std::{path::PathBuf, time::Duration};

/// Flags shared by `serve` and `dev`.
#[derive(Clone, Debug, clap::Args)]
pub struct NodeArgs {
    /// This node's name, shown in responses (`x-neocloud-node`) and in the cluster view [default: the hostname].
    #[arg(long, env = "NEOCLOUD_NODE")]
    pub node: Option<String>,
    /// Where the node listens: the control API (/api, health included), MCP (/mcp), console and apps.
    #[arg(long, env = "NEOCLOUD_LISTEN", default_value = "127.0.0.1:8080")]
    pub listen: String,
    /// The shared platform store. Without it the node runs an embedded Postgres in --data-dir (one node).
    #[arg(long, env = "NEOCLOUD_DATABASE_URL", hide_env_values = true)]
    pub database_url: Option<String>,
    /// The node's own state: the bundle cache, and the embedded Postgres [default: ~/.neocloud].
    #[arg(long, env = "NEOCLOUD_DATA_DIR")]
    pub data_dir: Option<PathBuf>,
    /// Host suffix for host-routed apps: <app>.<domain>, previews at <revision>.<app>.<domain>.
    #[arg(long, env = "NEOCLOUD_APP_DOMAIN", default_value = "localhost")]
    pub app_domain: String,
    /// Local, content-addressed cache of bundles [default: <data-dir>/bundles].
    #[arg(long, env = "NEOCLOUD_BUNDLE_CACHE")]
    pub bundle_cache: Option<PathBuf>,
    /// VMs per loaded app on this node.
    #[arg(long, env = "NEOCLOUD_POOL_SIZE", default_value_t = 2, value_parser = clap::value_parser!(u16).range(1..=32))]
    pub pool_size: u16,
    /// Seconds without traffic before an app is unloaded from this node.
    #[arg(long, env = "NEOCLOUD_IDLE_EVICT_SECS", default_value_t = 120)]
    pub idle_evict_secs: u64,
    /// Seconds between re-reads of the active revisions, in case a deploy notification was missed.
    #[arg(long, env = "NEOCLOUD_POLL_SECS", default_value_t = 5)]
    pub poll_secs: u64,
    /// The longest one call into an app may take (a handler, a message, a cron run), in milliseconds.
    #[arg(long, env = "NEOCLOUD_CALL_BUDGET_MS", default_value_t = 10_000, value_parser = clap::value_parser!(u64).range(100..))]
    pub call_budget_ms: u64,
    /// Each VM's heap limit, in MiB.
    #[arg(long, env = "NEOCLOUD_VM_MEMORY_MB", default_value_t = 64, value_parser = clap::value_parser!(u64).range(8..=4096))]
    pub vm_memory_mb: u64,
    /// Encrypts secrets at rest. Every node needs the same value.
    #[arg(long, env = "NEOCLOUD_CLUSTER_KEY", hide_env_values = true)]
    pub cluster_key: Option<String>,
    /// When set, the control API and MCP require `Authorization: Bearer <token>`.
    #[arg(long, env = "NEOCLOUD_API_TOKEN", hide_env_values = true)]
    pub api_token: Option<String>,
    /// The cache port's Valkey adapter (redis://host:port).
    #[arg(long, env = "NEOCLOUD_VALKEY_URL")]
    pub valkey_url: Option<String>,
    /// The queue port's Kafka adapter (comma-separated host:port).
    #[arg(long, env = "NEOCLOUD_KAFKA_BROKERS", value_delimiter = ',')]
    pub kafka_brokers: Vec<String>,
    /// Partitions per Kafka topic.
    #[arg(long, env = "NEOCLOUD_KAFKA_PARTITIONS", default_value_t = 6, value_parser = clap::value_parser!(i32).range(1..=64))]
    pub kafka_partitions: i32,
    /// Serve the console from this directory instead of the embedded build (console development).
    #[arg(long, env = "NEOCLOUD_CONSOLE_DIR")]
    pub console_dir: Option<PathBuf>,
    /// Seconds between syncs of each catalog app's releases, the backstop for a missed or unreachable webhook
    /// (0: webhooks and "sync now" only).
    #[arg(long, env = "NEOCLOUD_SOURCE_POLL_SECS", default_value_t = 60)]
    pub source_poll_secs: u64,
}

/// What a node runs with: the runtime's [`Settings`], the API's and the catalog's, and the choices only the binary
/// acts on (where to listen, which database and adapters).
#[derive(Clone, Debug)]
pub struct Config {
    pub settings: Settings,
    pub api: ApiSettings,
    /// How often each catalog app's releases are re-read (`None`: only on a webhook or "sync now").
    pub source_poll: Option<Duration>,
    pub listen: String,
    /// `None`: run an embedded Postgres (one node).
    pub database_url: Option<String>,
    pub data_dir: PathBuf,
    pub cluster_key: Option<String>,
    pub valkey_url: Option<String>,
    pub kafka_brokers: Option<Vec<String>>,
    pub kafka_partitions: i32,
}

/// An empty value counts as unset, so compose files can pass `${VAR:-}` through.
fn set(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.trim().is_empty())
}

/// `~/.neocloud`, shared by every node and project on this machine (the embedded Postgres server lives there).
pub fn home_dir() -> PathBuf {
    std::env::var("HOME").map_or_else(|_| PathBuf::from(".neocloud"), |home| PathBuf::from(home).join(".neocloud"))
}

impl Config {
    pub fn from_args(args: NodeArgs) -> Self {
        let data_dir = args.data_dir.unwrap_or_else(home_dir);
        let node = set(args.node)
            .or_else(|| set(std::env::var("HOSTNAME").ok()))
            .unwrap_or_else(|| "node".to_owned());
        let cluster_key = set(args.cluster_key);
        let brokers: Vec<String> = args.kafka_brokers.into_iter().map(|b| b.trim().to_owned()).filter(|b| !b.is_empty()).collect();
        let settings = Settings {
            node,
            app_domain: args.app_domain.to_lowercase(),
            bundle_cache: args.bundle_cache.unwrap_or_else(|| data_dir.join("bundles")),
            pool_size: usize::from(args.pool_size),
            idle_evict: Duration::from_secs(args.idle_evict_secs),
            poll: Duration::from_secs(args.poll_secs.max(1)),
            call_budget: Duration::from_millis(args.call_budget_ms),
            vm_memory_bytes: usize::try_from(args.vm_memory_mb * 1024 * 1024).unwrap_or(64 * 1024 * 1024),
        };
        let api = ApiSettings { token: set(args.api_token), console_dir: args.console_dir, secrets_encrypted: cluster_key.is_some() };
        Self {
            settings,
            api,
            source_poll: (args.source_poll_secs > 0).then(|| Duration::from_secs(args.source_poll_secs.max(10))),
            listen: args.listen,
            database_url: set(args.database_url),
            cluster_key,
            valkey_url: set(args.valkey_url),
            kafka_brokers: (!brokers.is_empty()).then_some(brokers),
            kafka_partitions: args.kafka_partitions,
            data_dir,
        }
    }
}
