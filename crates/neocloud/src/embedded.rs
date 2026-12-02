//! A single node with no external Postgres: the node runs one itself, with `postgresql_embedded` (the official
//! Postgres server binaries, fetched once and cached, run as a child process).
//!
//! It is the same Postgres the cluster uses, so LISTEN/NOTIFY, `UNLOGGED` tables, roles and schemas, `SKIP LOCKED` and
//! every adapter behave identically. Data lives under `NEOCLOUD_DATA_DIR/postgres` and survives restarts. It
//! listens on loopback only, so it is for one node: a cluster points every node at a shared Postgres with
//! `NEOCLOUD_DATABASE_URL`.

use postgresql_embedded::{PostgreSQL, Settings};
use std::path::Path;

pub struct EmbeddedPostgres(PostgreSQL);

impl EmbeddedPostgres {
    /// Start (installing on first use) and return the server and a connection URL for the `neocloud` database.
    pub async fn start(data_dir: &Path) -> anyhow::Result<(Self, String)> {
        tokio::fs::create_dir_all(data_dir).await?;
        // initdb runs once, so the superuser's password must be the same on every start: keep it beside the data
        let password_path = data_dir.join("postgres.password");
        let password = match tokio::fs::read_to_string(&password_path).await {
            Ok(password) if !password.trim().is_empty() => password.trim().to_owned(),
            _ => {
                let mut bytes = [0u8; 18];
                getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no randomness for a password: {e}"))?;
                let password: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
                tokio::fs::write(&password_path, &password).await?;
                password
            }
        };
        // initdb's superuser is `postgres` whatever `username` says, so the URL keeps the default user
        let settings = Settings {
            // the server binaries are shared by every data dir on the machine (`NEOCLOUD_POSTGRES_DIR` moves them,
            // e.g. into a container's volume); only the data is per node
            installation_dir: std::env::var("NEOCLOUD_POSTGRES_DIR")
                .map_or_else(|_| crate::config::home_dir().join("postgres-server"), std::path::PathBuf::from),
            data_dir: data_dir.join("postgres"),
            password_file: data_dir.join("postgres.pwfile"),
            host: "127.0.0.1".to_owned(),
            port: 0,
            password,
            temporary: false,
            ..Settings::default()
        };
        let mut server = PostgreSQL::new(settings);
        tracing::info!(dir = %data_dir.display(), "starting embedded Postgres (the first start downloads the server)");
        server.setup().await?;
        server.start().await?;
        if !server.database_exists("neocloud").await? {
            server.create_database("neocloud").await?;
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
