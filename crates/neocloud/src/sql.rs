//! The SQL port (`neocloud:sql`): each app gets its own Postgres schema and role. Every call runs in a transaction
//! that switches to the app's role and schema (`SET LOCAL ROLE`, `SET LOCAL search_path`), so an app can only see
//! its own tables. The dialect is Postgres; a Postgres-wire-compatible database is the natural other adapter.

use crate::ports::{BoxFuture, PortResult};
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, Row, Transaction, postgres::PgArguments, query::Query};
use std::collections::HashSet;
use parking_lot::Mutex;


/// Dynamic SQL built only from constants and validated names (the app's own SQL runs under its own role), so it's safe to send.
macro_rules! safe {
    ($($t:tt)*) => { sqlx::AssertSqlSafe(format!($($t)*)) };
}

pub trait SqlPort: Send + Sync {
    /// Rows as JSON objects: a `SELECT`, or a statement with `RETURNING`.
    fn query<'a>(&'a self, app: &'a str, sql: &'a str, params: Vec<Value>) -> BoxFuture<'a, PortResult<Value>>;
    /// Any statement; returns `{ rows_affected }`.
    fn exec<'a>(&'a self, app: &'a str, sql: &'a str, params: Vec<Value>) -> BoxFuture<'a, PortResult<Value>>;
    /// Statements in one transaction: all apply or none do. Each result is `{ rows }` or `{ rows_affected }`.
    fn batch<'a>(&'a self, app: &'a str, statements: Vec<(String, Vec<Value>, bool)>) -> BoxFuture<'a, PortResult<Value>>;
}

pub struct PostgresSql {
    pool: PgPool,
    provisioned: Mutex<HashSet<String>>,
}

impl PostgresSql {
    pub fn new(pool: PgPool) -> Self {
        Self { pool, provisioned: Mutex::default() }
    }

    /// The app's role and schema name: `nc_app_<name>` with hyphens as underscores.
    fn role(app: &str) -> String {
        format!("nc_app_{}", app.replace('-', "_"))
    }

    /// Create the app's role and schema once (idempotent, safe across nodes).
    async fn provision(&self, app: &str) -> PortResult<String> {
        let role = Self::role(app);
        if self.provisioned.lock().contains(&role) {
            return Ok(role);
        }
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))").bind(&role).execute(&mut *tx).await?;
        let exists = sqlx::query("SELECT 1 FROM pg_roles WHERE rolname = $1").bind(&role).fetch_optional(&mut *tx).await?.is_some();
        if !exists {
            // the role name is generated from a validated app name, so it is safe to splice
            sqlx::raw_sql(safe!("CREATE ROLE \"{role}\" NOLOGIN")).execute(&mut *tx).await?;
        }
        sqlx::raw_sql(safe!(
            "CREATE SCHEMA IF NOT EXISTS \"{role}\" AUTHORIZATION \"{role}\"; \
             GRANT \"{role}\" TO CURRENT_USER; \
             REVOKE ALL ON SCHEMA public FROM \"{role}\";"
        ))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        self.provisioned.lock().insert(role.clone());
        Ok(role)
    }

    async fn enter(&self, app: &str) -> PortResult<Transaction<'static, Postgres>> {
        let role = self.provision(app).await?;
        let mut tx = self.pool.begin().await?;
        sqlx::raw_sql(safe!("SET LOCAL ROLE \"{role}\"; SET LOCAL search_path TO \"{role}\"; SET LOCAL statement_timeout = '10s'"))
            .execute(&mut *tx)
            .await?;
        Ok(tx)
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

async fn run_query(tx: &mut Transaction<'static, Postgres>, sql: &str, params: Vec<Value>) -> PortResult<Value> {
    let wrapped = format!("WITH ds_rows AS ({sql}) SELECT coalesce(json_agg(ds_rows), '[]'::json) FROM ds_rows");
    let row = bind(sqlx::query(sqlx::AssertSqlSafe(wrapped)), params).fetch_one(&mut **tx).await?;
    Ok(row.get::<Value, _>(0))
}

async fn run_exec(tx: &mut Transaction<'static, Postgres>, sql: &str, params: Vec<Value>) -> PortResult<Value> {
    let done = if params.is_empty() {
        // the app's own SQL, run under its own role and schema
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_owned())).execute(&mut **tx).await?
    } else {
        bind(sqlx::query(sqlx::AssertSqlSafe(sql.to_owned())), params).execute(&mut **tx).await?
    };
    Ok(json!({ "rows_affected": done.rows_affected() }))
}

impl SqlPort for PostgresSql {
    fn query<'a>(&'a self, app: &'a str, sql: &'a str, params: Vec<Value>) -> BoxFuture<'a, PortResult<Value>> {
        Box::pin(async move {
            let mut tx = self.enter(app).await?;
            let rows = run_query(&mut tx, sql, params).await?;
            tx.commit().await?;
            Ok(rows)
        })
    }

    fn exec<'a>(&'a self, app: &'a str, sql: &'a str, params: Vec<Value>) -> BoxFuture<'a, PortResult<Value>> {
        Box::pin(async move {
            let mut tx = self.enter(app).await?;
            let result = run_exec(&mut tx, sql, params).await?;
            tx.commit().await?;
            Ok(result)
        })
    }

    fn batch<'a>(&'a self, app: &'a str, statements: Vec<(String, Vec<Value>, bool)>) -> BoxFuture<'a, PortResult<Value>> {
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
