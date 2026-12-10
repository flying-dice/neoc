//! A single node with no external Postgres: the node runs one itself, with `postgresql_embedded` (the official
//! Postgres server binaries, fetched once and cached, run as a child process).
//!
//! It is the same Postgres the cluster uses, so LISTEN/NOTIFY, `UNLOGGED` tables, roles and schemas, `SKIP LOCKED` and
//! every adapter behave identically. Data lives under `NEOCLOUD_DATA_DIR/postgres` and survives restarts. It
//! listens on loopback only, so it is for one node: a cluster points every node at a shared Postgres with
//! `NEOCLOUD_DATABASE_URL`.

use anyhow::Context as _;
use postgresql_embedded::{PostgreSQL, Settings};
use std::{path::Path, time::Duration};

pub struct EmbeddedPostgres(PostgreSQL);

impl EmbeddedPostgres {
    /// Start (installing on first use) and return the server and a connection URL for the `neocloud` database.
    pub async fn start(data_dir: &Path) -> anyhow::Result<(Self, String)> {
        tokio::fs::create_dir_all(data_dir)
            .await
            .with_context(|| format!("opening node data directory {}", data_dir.display()))?;
        // initdb runs once, so the superuser's password must be the same on every start: keep it beside the data
        let password_path = data_dir.join("postgres.password");
        let saved = match tokio::fs::read_to_string(&password_path).await {
            Ok(password) => password,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => {
                return Err(error).with_context(|| {
                    format!("reading embedded PostgreSQL password file {}", password_path.display())
                });
            }
        };
        let password = if saved.trim().is_empty() {
            let password = neocloud_domain::token::random_hex(18)?;
            tokio::fs::write(&password_path, &password).await.with_context(|| {
                format!("saving embedded PostgreSQL password file {}", password_path.display())
            })?;
            password
        } else {
            saved.trim().to_owned()
        };
        // initdb's superuser is `postgres` whatever `username` says, so the URL keeps the default user
        let settings = Settings {
            // the server binaries are shared by every data dir on the machine (`NEOCLOUD_POSTGRES_DIR` moves them,
            // e.g. into a container's volume); only the data is per node
            installation_dir: std::env::var("NEOCLOUD_POSTGRES_DIR")
                .map_or_else(|_| crate::config::home_dir().join("postgres-server"), std::path::PathBuf::from),
            data_dir: data_dir.join("postgres"),
            password_file: password_path,
            host: "127.0.0.1".to_owned(),
            port: 0,
            password,
            temporary: false,
            // initdb can spend more than the library's default five seconds on a busy disk.
            timeout: Some(Duration::from_secs(30)),
            ..Settings::default()
        };
        tracing::info!(dir = %data_dir.display(), "starting embedded Postgres (the first start downloads the server)");
        let mut server = setup(settings, data_dir)
            .await
            .with_context(|| format!("setting up embedded PostgreSQL in {}", data_dir.display()))?;
        server.start().await.with_context(|| {
            format!(
                "starting embedded PostgreSQL; see {}",
                server.settings().data_dir.join("start.log").display()
            )
        })?;
        if !server
            .database_exists("neocloud")
            .await
            .context("checking the neocloud database on embedded PostgreSQL")?
        {
            server
                .create_database("neocloud")
                .await
                .context("creating the neocloud database on embedded PostgreSQL")?;
        }
        let url = server.settings().url("neocloud");
        tracing::info!(port = server.settings().port, "embedded Postgres ready");
        Ok((Self(server), url))
    }

    pub async fn stop(&self) {
        if let Err(error) = self.0.stop().await {
            tracing::warn!(%error, "embedded Postgres did not stop cleanly");
        }
    }
}

/// Keep the permanent cluster path absent until initdb succeeds. Upstream recognizes a cluster by
/// postgresql.conf, a file initdb creates before bootstrapping the system catalogs.
async fn setup(settings: Settings, data_dir: &Path) -> anyhow::Result<PostgreSQL> {
    if settings.data_dir.try_exists()? {
        let mut server = PostgreSQL::new(settings);
        server.setup().await?;
        return Ok(server);
    }
    let destination = settings.data_dir.clone();
    let staging = tempfile::Builder::new().prefix(".postgres-init-").tempdir_in(data_dir)?;
    let mut initializing =
        PostgreSQL::new(Settings { data_dir: staging.path().join("postgres"), ..settings });
    initializing.setup().await?;
    let initialized = initializing.settings();
    tokio::fs::rename(&initialized.data_dir, &destination).await?;
    Ok(PostgreSQL::new(Settings { data_dir: destination, ..initialized.clone() }))
}
