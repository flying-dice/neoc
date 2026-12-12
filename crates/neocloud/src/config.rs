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
    /// Serve a namespace's apps by their bare names on a listener of their own, `<namespace>=<address>` (repeatable,
    /// or comma-separated): `/apps/<app>/…` and host names under the app domain, and no console, API or MCP.
    #[arg(long, env = "NEOCLOUD_NAMESPACE_LISTEN", value_delimiter = ',', hide_env_values = true)]
    pub namespace_listen: Vec<String>,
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
    #[arg(long, env = "NEOCLOUD_POOL_SIZE", default_value_t = 2, value_parser = |s: &str| number::<u16>(s, 2, 1..=32))]
    pub pool_size: u16,
    /// Seconds without traffic before an app is unloaded from this node.
    #[arg(long, env = "NEOCLOUD_IDLE_EVICT_SECS", default_value_t = 120, value_parser = |s: &str| number::<u64>(s, 120, 0..=u64::MAX))]
    pub idle_evict_secs: u64,
    /// Seconds between re-reads of the active revisions, in case a deploy notification was missed.
    #[arg(long, env = "NEOCLOUD_POLL_SECS", default_value_t = 5, value_parser = |s: &str| number::<u64>(s, 5, 0..=u64::MAX))]
    pub poll_secs: u64,
    /// The longest one call into an app may take (a handler, a message, a cron run), in milliseconds.
    #[arg(long, env = "NEOCLOUD_CALL_BUDGET_MS", default_value_t = 10_000, value_parser = |s: &str| number::<u64>(s, 10_000, 100..=u64::MAX))]
    pub call_budget_ms: u64,
    /// Each VM's heap limit, in MiB.
    #[arg(long, env = "NEOCLOUD_VM_MEMORY_MB", default_value_t = 64, value_parser = |s: &str| number::<u64>(s, 64, 8..=4096))]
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
    #[arg(long, env = "NEOCLOUD_KAFKA_PARTITIONS", default_value_t = 6, value_parser = |s: &str| number::<i32>(s, 6, 1..=64))]
    pub kafka_partitions: i32,
    /// Serve the console from this directory instead of the embedded build (console development).
    #[arg(long, env = "NEOCLOUD_CONSOLE_DIR")]
    pub console_dir: Option<PathBuf>,
    /// Seconds between syncs of each catalog app's releases, the backstop for a missed or unreachable webhook
    /// (0: webhooks and "sync now" only).
    #[arg(long, env = "NEOCLOUD_SOURCE_POLL_SECS", default_value_t = 60, value_parser = |s: &str| number::<u64>(s, 60, 0..=u64::MAX))]
    pub source_poll_secs: u64,
}

/// A namespace's own listener: `<namespace>=<address>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamespaceListen {
    pub namespace: String,
    pub listen: String,
    /// Where people reach the listener, when it isn't where it is bound (a proxy, a host name of its own).
    pub url: Option<String>,
}

/// A listener's public URL, the origin its apps' paths are added to: `http` or `https`, a host, and no path, user, query
/// or fragment. A path prefix can't be kept: an app's absolute links (`/apps/todos/`) would leave it for the main one.
fn public_url(url: &str) -> Result<String, String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("public URL starts with http:// or https://".to_owned());
    }
    let parsed = reqwest::Url::parse(url).map_err(|e| format!("public URL isn't a URL ({e})"))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none_or(str::is_empty) {
        return Err("public URL is http:// or https:// and a host".to_owned());
    }
    if parsed.path() != "/" {
        return Err(
            "public URL is an origin with no path: the apps' absolute links start at its root".to_owned()
        );
    }
    if parsed.query().is_some()
        || parsed.fragment().is_some()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err("public URL has no user, query or fragment: it is the base of the apps' paths".to_owned());
    }
    // the canonical spelling, the base the apps' paths are added to
    Ok(parsed.as_str().trim_end_matches('/').to_owned())
}

/// `<namespace>=<address>[=<public URL>]`; an empty value is unset, as for every setting.
fn namespace_listen(text: &str) -> Result<Option<NamespaceListen>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    // a setting may carry a credential by mistake (a public URL with a password or a token): no message repeats it
    let (namespace, listen) = text
        .trim()
        .split_once('=')
        .ok_or_else(|| "use <namespace>=<address>[=<public URL>], as dev=127.0.0.1:8081".to_owned())?;
    if !neocloud_domain::app::valid_namespace(namespace) {
        return Err("the namespace is 1-16 lowercase letters and digits, starting with a letter".to_owned());
    }
    let (listen, url) = match listen.split_once('=') {
        Some((listen, url)) => (listen, Some(url.trim().trim_end_matches('/'))),
        None => (listen, None),
    };
    if listen.trim().is_empty() {
        return Err(format!("give the address the {namespace} namespace listens on"));
    }
    let url =
        url.map(public_url).transpose().map_err(|reason| format!("the {namespace} namespace's {reason}"))?;
    Ok(Some(NamespaceListen { namespace: namespace.to_owned(), listen: listen.trim().to_owned(), url }))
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
    /// Namespaces served on listeners of their own, each at most once.
    pub namespace_listen: Vec<NamespaceListen>,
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

/// The same for a path.
fn set_path(value: Option<PathBuf>) -> Option<PathBuf> {
    value.filter(|v| !v.as_os_str().is_empty())
}

/// A numeric setting: an empty value is unset (the default), anything else must be a number inside `range`.
fn number<T>(text: &str, default: T, range: std::ops::RangeInclusive<T>) -> Result<T, String>
where
    T: std::str::FromStr + PartialOrd + std::fmt::Display + Copy,
{
    if text.trim().is_empty() {
        return Ok(default);
    }
    let value: T = text.trim().parse().map_err(|_| format!("`{text}` is not a number"))?;
    if range.contains(&value) {
        Ok(value)
    } else {
        Err(format!("{value} is not in {}..={}", range.start(), range.end()))
    }
}

/// `~/.neocloud`, shared by every node and project on this machine (the embedded Postgres server lives there).
pub fn home_dir() -> PathBuf {
    std::env::var("HOME")
        .map_or_else(|_| PathBuf::from(".neocloud"), |home| PathBuf::from(home).join(".neocloud"))
}

/// The key a single node made on its first start: read from `<data-dir>/cluster.key`, or generated and written there
/// (owner-only). `None` when it can be neither read nor written, which `serve` says loudly.
fn local_cluster_key(data_dir: &std::path::Path) -> Option<String> {
    use std::io::Write;
    let path = data_dir.join("cluster.key");
    if let Ok(existing) = std::fs::read_to_string(&path) {
        return set(Some(existing.trim().to_owned()));
    }
    let key = neocloud_domain::token::random_hex(32).ok()?;
    let written = std::fs::create_dir_all(data_dir).and_then(|()| {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(&path)?.write_all(key.as_bytes())
    });
    match written {
        Ok(()) => Some(key),
        // another node on this data directory won the race: use its key
        Err(_) => {
            std::fs::read_to_string(&path).ok().and_then(|existing| set(Some(existing.trim().to_owned())))
        }
    }
}

impl Config {
    /// The node's configuration, or why a setting is refused (`--namespace-listen` is checked here rather than by the
    /// flag parser, so its error never repeats the value, which may hold a credential).
    pub fn from_args(args: NodeArgs) -> anyhow::Result<Self> {
        let data_dir = set_path(args.data_dir).unwrap_or_else(home_dir);
        let node = set(args.node)
            .or_else(|| set(std::env::var("HOSTNAME").ok()))
            .unwrap_or_else(|| "node".to_owned());
        let database_url = set(args.database_url);
        // a single node (its own embedded Postgres) seals its secrets under a key it makes once and keeps beside its data;
        // a cluster must be given one, because every node needs the same
        let cluster_key = set(args.cluster_key)
            .or_else(|| if database_url.is_none() { local_cluster_key(&data_dir) } else { None });
        let brokers: Vec<String> =
            args.kafka_brokers.into_iter().map(|b| b.trim().to_owned()).filter(|b| !b.is_empty()).collect();
        let mut listeners: Vec<NamespaceListen> = Vec::new();
        for (index, text) in args.namespace_listen.iter().enumerate() {
            match namespace_listen(text) {
                Ok(Some(listener)) => listeners.push(listener),
                Ok(None) => {}
                Err(reason) => anyhow::bail!("--namespace-listen, entry {}: {reason}", index + 1),
            }
        }
        let settings = Settings {
            node,
            app_domain: args.app_domain.to_lowercase(),
            bundle_cache: set_path(args.bundle_cache).unwrap_or_else(|| data_dir.join("bundles")),
            pool_size: usize::from(args.pool_size),
            idle_evict: Duration::from_secs(args.idle_evict_secs),
            poll: Duration::from_secs(args.poll_secs.max(1)),
            call_budget: Duration::from_millis(args.call_budget_ms),
            vm_memory_bytes: usize::try_from(args.vm_memory_mb * 1024 * 1024).unwrap_or(64 * 1024 * 1024),
            // the ports the namespaces' listeners are bound to, filled in once they are (a port may be 0)
            namespace_listen: std::collections::BTreeMap::new(),
        };
        let api = ApiSettings {
            token: set(args.api_token),
            console_dir: set_path(args.console_dir),
            secrets_encrypted: cluster_key.is_some(),
        };
        Ok(Self {
            settings,
            api,
            source_poll: (args.source_poll_secs > 0)
                .then(|| Duration::from_secs(args.source_poll_secs.max(10))),
            listen: args.listen,
            namespace_listen: listeners,
            database_url,
            cluster_key,
            valkey_url: set(args.valkey_url),
            kafka_brokers: (!brokers.is_empty()).then_some(brokers),
            kafka_partitions: args.kafka_partitions,
            data_dir,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_numeric_setting_is_the_default_and_a_bad_one_is_refused() {
        assert_eq!(number::<u16>("", 2, 1..=32), Ok(2));
        assert_eq!(number::<u16>("  ", 2, 1..=32), Ok(2));
        assert_eq!(number::<u16>("7", 2, 1..=32), Ok(7));
        assert!(number::<u16>("0", 2, 1..=32).is_err());
        assert!(number::<u16>("many", 2, 1..=32).is_err());
    }

    #[test]
    fn a_namespace_listener_is_a_namespace_and_an_address() {
        use clap::Parser as _;
        let parsed = |text| namespace_listen(text);
        assert_eq!(
            parsed(" dev=127.0.0.1:8081 "),
            Ok(Some(NamespaceListen { namespace: "dev".into(), listen: "127.0.0.1:8081".into(), url: None }))
        );
        assert_eq!(
            parsed("dev=0.0.0.0:8081=https://dev.example.test/"),
            Ok(Some(NamespaceListen {
                namespace: "dev".into(),
                listen: "0.0.0.0:8081".into(),
                url: Some("https://dev.example.test".into())
            }))
        );
        assert_eq!(parsed(""), Ok(None));
        for bad in [
            "dev",
            "Dev=127.0.0.1:1",
            "2dev=127.0.0.1:1",
            "dev=",
            "dev~x=127.0.0.1:1",
            "dev=127.0.0.1:1=dev.example",
            "dev=127.0.0.1:1=https:dev.example",
            "dev=127.0.0.1:1=https://example.test/dev",
            "dev=127.0.0.1:1=https://dev.example/#/",
            "dev=127.0.0.1:1=https://dev.example/?x=1",
            "dev=127.0.0.1:1=ftp://dev.example",
            "dev=127.0.0.1:1=https://",
        ] {
            assert!(parsed(bad).is_err(), "{bad}");
        }
        // a scratch data dir: no test touches a real node's state (its cluster key)
        let scratch = std::env::temp_dir().join(format!("neocloud-listen-test-{}", std::process::id()));
        let data_dir = scratch.to_string_lossy().into_owned();
        let cli = crate::cli::Cli::try_parse_from([
            "neocloud",
            "serve",
            "--data-dir",
            &data_dir,
            "--namespace-listen",
            "dev=127.0.0.1:8081",
            "--namespace-listen",
            "qa=127.0.0.1:8082,staging=127.0.0.1:8083",
        ])
        .expect("the flags parse");
        let crate::cli::Command::Serve(args) = cli.command else { panic!("serve") };
        let cfg = Config::from_args(args).expect("the settings are valid");
        let names: Vec<&str> = cfg.namespace_listen.iter().map(|n| n.namespace.as_str()).collect();
        assert_eq!(names, ["dev", "qa", "staging"]);
        // refused, and the refusal never repeats the setting, which may hold a credential
        let secret = "dev=127.0.0.1:1=https://user:hunter2@dev.example.test/?token=hunter2";
        let cli = crate::cli::Cli::try_parse_from([
            "neocloud",
            "serve",
            "--data-dir",
            &data_dir,
            "--namespace-listen",
            secret,
        ])
        .expect("parsed");
        let crate::cli::Command::Serve(args) = cli.command else { panic!("serve") };
        let refused = Config::from_args(args).expect_err("refused").to_string();
        assert!(refused.contains("entry 1") && !refused.contains("hunter2"), "{refused}");
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn a_single_node_makes_its_cluster_key_once_and_keeps_it() {
        let dir = std::env::temp_dir().join(format!("neocloud-key-test-{}", std::process::id()));
        let first = local_cluster_key(&dir).expect("a key is made");
        assert_eq!(first.len(), 64);
        assert_eq!(local_cluster_key(&dir).as_deref(), Some(first.as_str()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
