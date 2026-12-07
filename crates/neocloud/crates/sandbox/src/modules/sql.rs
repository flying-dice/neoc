//! The app’s default SQL database and the interface for SQL URI imports.

use super::{Platform, bound::Bound, context, json_handle, port_error};
use mlua_ir::{Object, Unknown};
use neoc_vm::mlua;
use neoc_vm_lib_json::json::{Array, Node};
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

/// A statement in a `sql.batch`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Statement {
    /// The SQL.
    pub sql: String,
    /// Positional parameters (`$1`, `$2`, …).
    #[serde(default)]
    pub params: Vec<Value>,
    /// Return the rows (a query or `RETURNING`) instead of `rows_affected`.
    #[serde(default)]
    pub rows: bool,
}

mlua_ir::unknown_reason!(
    /// Why a batch has no declared shape.
    BatchStatements = "a list of { sql: string, params: {any}?, rows: boolean? }"
);

mlua_ir::unknown_reason!(
    /// Why a SQL parameter has no declared shape.
    SqlParam =
        "a value bound to a positional parameter: a string, number, boolean, nil, or a table stored as JSON"
);

type Parameters = Option<Vec<Unknown<SqlParam>>>;

fn params(given: Parameters) -> Vec<Value> {
    given.unwrap_or_default().into_iter().map(|p| p.value).collect()
}

// The three calls, in a given scope: the app's own (`ctx.app`) or a binding's.

#[tracing::instrument(target = "neoc_perf", level = "trace", name = "sql.query", skip_all)]
async fn query(
    platform: &Platform,
    scope: &str,
    sql: &str,
    parameters: Parameters,
    read_only: bool,
) -> mlua::Result<Option<Node>> {
    let rows = if read_only {
        platform.sql.query_read_only(scope, sql, params(parameters)).await
    } else {
        platform.sql.query(scope, sql, params(parameters)).await
    };
    Ok(json_handle(rows.map_err(port_error)?))
}

async fn exec(platform: &Platform, scope: &str, sql: &str, parameters: Parameters) -> mlua::Result<u64> {
    let result = platform.sql.exec(scope, sql, params(parameters)).await.map_err(port_error)?;
    Ok(result.get("rows_affected").and_then(Value::as_u64).unwrap_or(0))
}

/// `call` names the script function in a malformed-statements error (`batch` or `sql.batch`).
async fn batch(
    platform: &Platform,
    scope: &str,
    statements: Unknown<BatchStatements>,
    call: &str,
) -> mlua::Result<Array> {
    let statements: Vec<Statement> =
        serde_json::from_value(statements.value).map_err(|e| mlua::Error::runtime(format!("{call}: {e}")))?;
    let statements = statements.into_iter().map(|s| (s.sql, s.params, s.rows)).collect();
    let result = platform.sql.batch(scope, statements).await.map_err(port_error)?;
    Ok(Array::from_items(result.as_array().cloned().unwrap_or_default()))
}

/// A SQL database opened by its resource URI. Statements run under its own role and schema.
#[derive(Clone, Debug, Object)]
#[shape(module = "neocloud:sql")]
pub struct SqlDatabase {
    pub(super) inner: Arc<Bound>,
}

#[mlua_ir::object(module = "neocloud:sql")]
impl SqlDatabase {
    /// The resource address.
    #[get]
    pub fn uri(&self) -> String {
        self.inner.resolved.uri.to_string()
    }

    /// The historical binding name, or the URI for an import.
    #[get]
    pub fn binding(&self) -> String {
        self.inner.binding.clone()
    }

    /// Whether the owner shares it for reading only (`query` runs read-only; `exec` and `batch` are refused).
    #[get]
    pub fn read_only(&self) -> bool {
        self.inner.resolved.read_only
    }

    /// Rows of a query as one `@neoc/json` array of row objects.
    pub async fn query(
        &self,
        sql: String,
        parameters: Option<Vec<Unknown<SqlParam>>>,
    ) -> mlua::Result<Option<Node>> {
        let b = &self.inner;
        let resolved = b.access(false).await?;
        query(b.platform(), &resolved.scope(), &sql, parameters, resolved.read_only).await
    }

    /// Run a statement; returns how many rows it changed.
    pub async fn exec(&self, sql: String, parameters: Option<Vec<Unknown<SqlParam>>>) -> mlua::Result<u64> {
        let scope = self.inner.access(true).await?.scope();
        exec(self.inner.platform(), &scope, &sql, parameters).await
    }

    /// Statements in one transaction (all apply or none do); one result each, as one `@neoc/json` array.
    pub async fn batch(&self, statements: Unknown<BatchStatements>) -> mlua::Result<Array> {
        let scope = self.inner.access(true).await?.scope();
        batch(self.inner.platform(), &scope, statements, "batch").await
    }
}

#[mlua_ir::module("neocloud:sql")]
pub mod api {
    use super::{Array, BatchStatements, Bound, Node, SqlDatabase, SqlParam, context};
    use mlua_ir::Unknown;
    use neoc_vm::mlua::{self, Lua};

    /// Historical: a SQL database through a named binding of a revision deployed before resource URIs. New deploys
    /// refuse `bindings`: declare the URI in `resource_allowlist` and `require("sql://<app>/<name>")` instead.
    pub fn bind(lua: &Lua, name: String) -> mlua::Result<SqlDatabase> {
        Ok(SqlDatabase { inner: Bound::open(lua, name, neocloud_domain::bundle::Kind::Sql)? })
    }

    /// Rows of a query (or a statement with `RETURNING`) as one `@neoc/json` array of row objects, in the app's own
    /// schema.
    #[host("Wait")]
    pub async fn query(
        lua: Lua,
        sql: String,
        parameters: Option<Vec<Unknown<SqlParam>>>,
    ) -> mlua::Result<Option<Node>> {
        let ctx = context(&lua)?;
        super::query(&ctx.platform, &ctx.app, &sql, parameters, false).await
    }

    /// Run a statement; returns how many rows it changed.
    #[host("Wait")]
    pub async fn exec(
        lua: Lua,
        sql: String,
        parameters: Option<Vec<Unknown<SqlParam>>>,
    ) -> mlua::Result<u64> {
        let ctx = context(&lua)?;
        super::exec(&ctx.platform, &ctx.app, &sql, parameters).await
    }

    /// Statements in one transaction (all apply or none do); one result each, as one `@neoc/json` array.
    #[host("Wait")]
    pub async fn batch(lua: Lua, statements: Unknown<BatchStatements>) -> mlua::Result<Array> {
        let ctx = context(&lua)?;
        super::batch(&ctx.platform, &ctx.app, statements, "sql.batch").await
    }
}
