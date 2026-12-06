//! The SQL port (`neocloud:sql`): each app gets its own Postgres schema and its own login role, and its SQL runs on
//! connections made as that role, never as the platform.
//!
//! An app's SQL is arbitrary text, so the role is the whole sandbox. It is `NOSUPERUSER NOINHERIT`, owns only its
//! schema, is a member of no role and holds no grant on the platform's tables. There is nothing for `SET ROLE`,
//! `RESET ROLE` or `SET SESSION AUTHORIZATION` to reach, and another app's schema is closed to it. The platform
//! connects as itself only to create the role and the schema (`provision`). The role's password derives from a secret
//! the store keeps sealed under the cluster key, so every node logs in alike and no flag is needed.
//!
//! The dialect is Postgres; a Postgres-wire-compatible database is the natural other adapter.

use neocloud_domain::token::sha256_hex;
use neocloud_ports::{BoxFuture, PortResult, SqlPort};
use parking_lot::Mutex;
use serde_json::{Value, json};
use sqlx::{
    PgPool, Postgres, Row, Transaction,
    postgres::{PgArguments, PgPoolOptions},
    query::Query,
};
use std::{collections::HashMap, time::Duration};

/// Dynamic SQL built only from constants and validated names, so it's safe to send. The app's own SQL never goes
/// through it: that runs as the app's role.
macro_rules! safe {
    ($($t:tt)*) => { sqlx::AssertSqlSafe(format!($($t)*)) };
}

/// Connections one app may hold open on a node.
const APP_CONNECTIONS: u32 = 4;
/// An idle app connection is closed after this long, so many quiet apps hold none.
const APP_IDLE: Duration = Duration::from_secs(30);
/// Postgres cuts identifiers at 63 bytes.
const MAX_ROLE: usize = 63;

pub struct PostgresSql {
    /// The platform's own pool: provisioning only.
    admin: PgPool,
    secret: String,
    /// One pool per app, each logging in as the app's role.
    pools: Mutex<HashMap<String, PgPool>>,
}

impl PostgresSql {
    pub(crate) fn new(admin: PgPool, secret: &str) -> Self {
        Self { admin, secret: secret.to_owned(), pools: Mutex::default() }
    }

    /// The role and schema name of an app (its default database) or a named database (`<owner>.<name>`):
    /// `nc_app_<scope>` with hyphens as underscores.
    fn role(app: &str) -> String {
        format!("nc_app_{}", app.replace('-', "_"))
    }

    /// The role's password: derived, so a node needs only the secret to log in.
    fn password(&self, role: &str) -> String {
        sha256_hex(format!("neocloud:sql-login:{}:{role}", self.secret).as_bytes())
    }

    /// Create the app's role and schema (idempotent, safe across nodes) and return its pool, once per app per node.
    async fn pool_for(&self, app: &str) -> PortResult<PgPool> {
        let role = Self::role(app);
        if let Some(pool) = self.pools.lock().get(&role) {
            return Ok(pool.clone());
        }
        // Postgres cuts names at 63 bytes, which could make two databases one
        if role.len() > MAX_ROLE {
            anyhow::bail!(
                "the SQL database {app} has too long a name: keep the app's and the database's names under 55 characters together"
            );
        }
        self.provision(&role).await?;
        let options = (*self.admin.connect_options()).clone().username(&role).password(&self.password(&role));
        let pool = PgPoolOptions::new()
            .max_connections(APP_CONNECTIONS)
            .idle_timeout(APP_IDLE)
            .connect_lazy_with(options);
        Ok(self.pools.lock().entry(role).or_insert(pool).clone())
    }

    /// Drop the app's database and its named ones: each role, with its schema and everything in it. Idempotent. Skipped
    /// when another app's name maps to the same role (`a-b` and `a_b` both become `nc_app_a_b`), which owns it too.
    pub(crate) async fn drop_databases(admin: &PgPool, app: &str) -> PortResult<()> {
        let shared = sqlx::query(
            "SELECT 1 FROM apps WHERE name <> $1 AND replace(name, '-', '_') = replace($1, '-', '_')",
        )
        .bind(app)
        .fetch_optional(admin)
        .await?;
        if shared.is_some() {
            return Ok(());
        }
        let prefix = format!("{}.", Self::role(app));
        let roles =
            sqlx::query("SELECT rolname FROM pg_roles WHERE rolname = $1 OR starts_with(rolname, $2)")
                .bind(Self::role(app))
                .bind(&prefix)
                .fetch_all(admin)
                .await?;
        for row in roles {
            let role: String = row.try_get(0)?;
            let mut tx = admin.begin().await?;
            sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))").bind(&role).execute(&mut *tx).await?;
            // the name came from pg_roles and was made from validated names
            sqlx::raw_sql(safe!("DROP OWNED BY \"{role}\"; DROP ROLE \"{role}\";")).execute(&mut *tx).await?;
            tx.commit().await?;
        }
        Ok(())
    }

    async fn provision(&self, role: &str) -> PortResult<()> {
        let mut tx = self.admin.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))").bind(role).execute(&mut *tx).await?;
        let exists = sqlx::query("SELECT 1 FROM pg_roles WHERE rolname = $1")
            .bind(role)
            .fetch_optional(&mut *tx)
            .await?
            .is_some();
        // the role name is generated from a validated app name and the password is hex, so both are safe to splice;
        // ALTER also moves a role made by an earlier version (NOLOGIN, a member of the platform user) onto this model
        let verb = if exists { "ALTER" } else { "CREATE" };
        let password = self.password(role);
        sqlx::raw_sql(safe!(
            "{verb} ROLE \"{role}\" LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS PASSWORD '{password}'; \
             CREATE SCHEMA IF NOT EXISTS \"{role}\" AUTHORIZATION \"{role}\"; \
             REVOKE ALL ON SCHEMA public FROM \"{role}\";"
        ))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn enter(&self, app: &str) -> PortResult<Transaction<'static, Postgres>> {
        let pool = self.pool_for(app).await?;
        let role = Self::role(app);
        // PostgreSQL applies all three commands in one exchange. SQLx still owns the
        // transaction and rolls it back if the caller is cancelled.
        Ok(pool
            .begin_with(safe!(
                "BEGIN; SET LOCAL search_path TO \"{role}\"; SET LOCAL statement_timeout = '10s'"
            ))
            .await?)
    }
}

fn bind(mut query: Query<'_, Postgres, PgArguments>, params: Vec<Value>) -> Query<'_, Postgres, PgArguments> {
    for param in params {
        query = match param {
            Value::Null => query.bind(None::<String>),
            Value::Bool(b) => query.bind(b),
            Value::Number(n) => match n.as_i64() {
                Some(i) => query.bind(i),
                None => query.bind(n.as_f64()),
            },
            Value::String(s) => query.bind(s),
            other => query.bind(other),
        };
    }
    query
}

async fn run_query(
    tx: &mut Transaction<'static, Postgres>,
    sql: &str,
    params: Vec<Value>,
) -> PortResult<Value> {
    let wrapped =
        format!("WITH ds_rows AS ({sql}) SELECT coalesce(json_agg(ds_rows), '[]'::json) FROM ds_rows");
    let row = bind(sqlx::query(sqlx::AssertSqlSafe(wrapped)), params).fetch_one(&mut **tx).await?;
    Ok(row.try_get::<Value, _>(0)?)
}

async fn run_exec(
    tx: &mut Transaction<'static, Postgres>,
    sql: &str,
    params: Vec<Value>,
) -> PortResult<Value> {
    let done = if params.is_empty() {
        // the app's own SQL, run on its own login and schema
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_owned())).execute(&mut **tx).await?
    } else {
        bind(sqlx::query(sqlx::AssertSqlSafe(sql.to_owned())), params).execute(&mut **tx).await?
    };
    Ok(json!({ "rows_affected": done.rows_affected() }))
}

impl SqlPort for PostgresSql {
    fn forget(&self, app: &str) {
        let (own, prefix) = (Self::role(app), format!("{}.", Self::role(app)));
        self.pools.lock().retain(|role, _| *role != own && !role.starts_with(&prefix));
    }

    fn query<'a>(
        &'a self,
        app: &'a str,
        sql: &'a str,
        params: Vec<Value>,
    ) -> BoxFuture<'a, PortResult<Value>> {
        Box::pin(async move {
            let mut tx = self.enter(app).await?;
            let rows = run_query(&mut tx, sql, params).await?;
            tx.commit().await?;
            Ok(rows)
        })
    }

    fn query_read_only<'a>(
        &'a self,
        app: &'a str,
        sql: &'a str,
        params: Vec<Value>,
    ) -> BoxFuture<'a, PortResult<Value>> {
        Box::pin(async move {
            let mut tx = self.enter(app).await?;
            sqlx::raw_sql("SET LOCAL transaction_read_only = on").execute(&mut *tx).await?;
            // a snapshot is taken now: after it, Postgres refuses to turn read-write back on in this transaction
            sqlx::query("SELECT 1").execute(&mut *tx).await?;
            let rows = run_query(&mut tx, sql, params).await?;
            tx.commit().await?;
            Ok(rows)
        })
    }

    fn exec<'a>(
        &'a self,
        app: &'a str,
        sql: &'a str,
        params: Vec<Value>,
    ) -> BoxFuture<'a, PortResult<Value>> {
        Box::pin(async move {
            let mut tx = self.enter(app).await?;
            let result = run_exec(&mut tx, sql, params).await?;
            tx.commit().await?;
            Ok(result)
        })
    }

    fn batch<'a>(
        &'a self,
        app: &'a str,
        statements: Vec<(String, Vec<Value>, bool)>,
    ) -> BoxFuture<'a, PortResult<Value>> {
        Box::pin(async move {
            let mut tx = self.enter(app).await?;
            let mut results = Vec::with_capacity(statements.len());
            for (sql, params, returns_rows) in statements {
                results.push(if returns_rows {
                    json!({ "rows": run_query(&mut tx, &sql, params).await? })
                } else {
                    run_exec(&mut tx, &sql, params).await?
                });
            }
            // any failure above returned early and dropped the transaction: nothing applied
            tx.commit().await?;
            Ok(Value::Array(results))
        })
    }
}
