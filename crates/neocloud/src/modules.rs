//! The platform API apps `require`: `neocloud:http`, `neocloud:kv`, `neocloud:cache`, `neocloud:sql`,
//! `neocloud:queue`, `neocloud:cron`, `neocloud:env` and `neocloud:node`.
//!
//! Each is an mlua-ir module like neoc's own, so its Luau declarations come from this Rust. They are
//! **reference-first**: a payload never turns into Lua tables.
//! - **requests** are a `Request` handle, read by field and method (`req.method`, `req:header("x")`, `req:json()`);
//! - **JSON values** (KV values, message bodies, SQL rows, cache maps and lists) come back as `lib:json` handles
//!   onto one Rust-held document, with scalars as plain values;
//! - **writes** take a handle or plain data.
//!
//! A table is built only when the script asks for one (`to_table()` on a handle).
//!
//! Every module finds its app in the VM (`AppContext`, one per VM), so the same module code serves every app.

#![allow(
    clippy::needless_pass_by_value,
    clippy::disallowed_methods,
    clippy::unused_async,
    clippy::unused_self,
    clippy::trivially_copy_pass_by_ref,
    clippy::module_name_repetitions
)]

use crate::{
    cache::{Command, Reply},
    vm::Platform,
};
use mlua_ir::{Object, Options};
use neoc_vm::mlua::{self, Function, Lua};
use neoc_vm_lib_json::json::{Array, Input, Node};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

/// What the app's entry registered.
#[derive(Default)]
pub struct Handlers {
    pub request: Option<Function>,
    pub schedule: Option<Function>,
    pub messages: HashMap<String, Function>,
}

/// One VM's app: what every platform function reaches through `lua.app_data_ref`.
pub struct AppContext {
    pub app: String,
    pub revision: String,
    pub platform: Arc<Platform>,
    pub handlers: Mutex<Handlers>,
    /// Variables, then secrets (a secret wins a name clash).
    pub env: BTreeMap<String, String>,
}

pub fn context(lua: &Lua) -> mlua::Result<Arc<AppContext>> {
    lua.app_data_ref::<Arc<AppContext>>()
        .map(|ctx| Arc::clone(&ctx))
        .ok_or_else(|| mlua::Error::runtime("the neocloud platform API is only available in an app's VM"))
}

fn port_error(error: anyhow::Error) -> mlua::Error {
    mlua::Error::runtime(error.to_string())
}

/// A JSON value as a script sees it: scalars as values, containers as `lib:json` handles, `null` as `nil`.
pub fn node(value: Value) -> Option<Node> {
    Node::root(value)
}

// ---- neocloud:http --------------------------------------------------------------------------------------------

mlua_ir::unknown_reason!(
    /// Why a handler's result has no declared shape.
    HandlerResult = "a string (text), a lib:json handle (sent as JSON), an http.response(...), or nil (204)"
);

/// One HTTP request to the app: a handle, read by field and method. The body is read only when asked for.
#[derive(Clone, Debug, Object)]
#[shape(module = "neocloud:http")]
pub struct Request {
    inner: Arc<RequestData>,
}

#[derive(Debug)]
pub struct RequestData {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub node: String,
}

impl Request {
    pub fn new(data: RequestData) -> Self {
        Self { inner: Arc::new(data) }
    }
}

#[mlua_ir::object(module = "neocloud:http")]
impl Request {
    /// The method, upper case (`GET`, `POST`, …).
    #[get]
    pub fn method(&self) -> String {
        self.inner.method.clone()
    }

    /// The path within the app, starting with `/`.
    #[get]
    pub fn path(&self) -> String {
        self.inner.path.clone()
    }

    /// The query string without the `?`, or `""`.
    #[get]
    pub fn query(&self) -> String {
        self.inner.query.clone()
    }

    /// The node serving the request.
    #[get]
    pub fn node(&self) -> String {
        self.inner.node.clone()
    }

    /// A header's value (case-insensitive name), or `nil`.
    pub fn header(&self, name: String) -> Option<String> {
        self.inner.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(&name)).map(|(_, v)| v.clone())
    }

    /// One query parameter's value, decoded (`+` and `%XX`), or `nil`.
    pub fn param(&self, name: String) -> Option<String> {
        self.inner.query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (url_decode(key) == name).then(|| url_decode(value))
        })
    }

    /// The body as text (lossy UTF-8).
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.inner.body).into_owned()
    }

    /// The body parsed as JSON: a `lib:json` handle for an object or array, a scalar, or `nil`. Raises for a body
    /// that is not JSON.
    pub fn json(&self) -> mlua::Result<Option<Node>> {
        let value: Value = serde_json::from_slice(&self.inner.body).map_err(|e| mlua::Error::runtime(format!("the body is not JSON: {e}")))?;
        Ok(node(value))
    }

    /// The body's length in bytes.
    pub fn length(&self) -> u32 {
        u32::try_from(self.inner.body.len()).unwrap_or(u32::MAX)
    }
}

/// A response with a status and headers, made by `http.response`.
#[derive(Clone, Debug, Object)]
#[shape(module = "neocloud:http")]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[mlua_ir::object(module = "neocloud:http")]
impl Response {
    /// The status code.
    #[get]
    pub fn status(&self) -> u16 {
        self.status
    }
}

/// A response body: text, or a `lib:json` handle or plain data (sent as JSON).
#[derive(mlua_ir::OneOf)]
pub enum Body {
    /// Text, sent as it is.
    Text(String),
    /// JSON: a handle (its document is copied) or plain data.
    Json(Input),
}

/// Form-style decoding: `+` is a space and `%XX` a byte; an invalid escape stays as it is, bad UTF-8 is replaced.
fn url_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|pair| std::str::from_utf8(pair).ok()).and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[i], hex) {
            (b'+', _) => out.push(b' '),
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 2;
            }
            (byte, _) => out.push(byte),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[mlua_ir::module("neocloud:http")]
pub mod http {
    use super::{Body, HandlerResult, Request, Response, context};
    use mlua_ir::{Callback, Unknown};
    use neoc_vm::mlua::{self, Lua};
    use std::collections::BTreeMap;

    /// Serve the app's HTTP requests: `fn(req)` returns a string (text/plain), a `lib:json` handle (JSON), an
    /// `http.response(...)`, or `nil` (204). One handler per app; registering again replaces it.
    pub fn on_request(lua: &Lua, handler: Callback<fn(req: Request) -> Unknown<HandlerResult>>) -> mlua::Result<()> {
        context(lua)?.handlers.lock().request = Some(handler.into_function());
        Ok(())
    }

    /// A response with a status, a body (text, or a handle or plain data sent as JSON) and headers.
    pub fn response(status: u16, body: Option<Body>, headers: Option<BTreeMap<String, String>>) -> mlua::Result<Response> {
        let mut headers: Vec<(String, String)> = headers.unwrap_or_default().into_iter().collect();
        let body = match body {
            None => Vec::new(),
            Some(Body::Text(text)) => {
                if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("content-type")) {
                    headers.push(("content-type".into(), "text/plain; charset=utf-8".into()));
                }
                text.into_bytes()
            }
            Some(Body::Json(input)) => {
                if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("content-type")) {
                    headers.push(("content-type".into(), "application/json".into()));
                }
                serde_json::to_vec(&input.into_value()).map_err(mlua::Error::external)?
            }
        };
        Ok(Response { status, headers, body })
    }
}

// ---- neocloud:kv ----------------------------------------------------------------------------------------------

/// How `kv.put` stores a value.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Options)]
#[serde(default, deny_unknown_fields)]
pub struct PutOptions {
    /// Seconds until the entry expires; it never does when not given.
    pub ttl: Option<f64>,
}

/// Which entries `kv.list` returns.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Options)]
#[serde(default, deny_unknown_fields)]
pub struct ListOptions {
    /// Only keys starting with this.
    pub prefix: Option<String>,
    /// At most this many (default 100, most 1000).
    pub limit: Option<i64>,
}

#[mlua_ir::module("neocloud:kv")]
pub mod kv {
    use super::{Array, Input, ListOptions, Node, PutOptions, context, node, port_error};
    use neoc_vm::mlua::{self, Lua};

    /// The value under `key`: a scalar, a `lib:json` handle for an object or array, or `nil`.
    #[host("Wait")]
    pub async fn get(lua: Lua, key: String) -> mlua::Result<Option<Node>> {
        let ctx = context(&lua)?;
        Ok(ctx.platform.kv.get(&ctx.app, &key).await.map_err(port_error)?.and_then(node))
    }

    /// Store `value` (a handle or plain data) under `key`, optionally expiring after `ttl` seconds.
    #[host("Wait")]
    pub async fn put(lua: Lua, key: String, value: Input, options: Option<PutOptions>) -> mlua::Result<()> {
        let ctx = context(&lua)?;
        let ttl = options.and_then(|o| o.ttl);
        ctx.platform.kv.put(&ctx.app, &key, value.into_value(), ttl).await.map_err(port_error)
    }

    /// Remove `key`; `true` if it was there.
    #[host("Wait")]
    pub async fn delete(lua: Lua, key: String) -> mlua::Result<bool> {
        let ctx = context(&lua)?;
        ctx.platform.kv.delete(&ctx.app, &key).await.map_err(port_error)
    }

    /// Entries in key order, as one `lib:json` array of `{ key, value, expires_in_secs }`.
    #[host("Wait")]
    pub async fn list(lua: Lua, options: Option<ListOptions>) -> mlua::Result<Array> {
        let ctx = context(&lua)?;
        let options = options.unwrap_or_default();
        let entries = ctx
            .platform
            .kv
            .list(&ctx.app, options.prefix.as_deref().unwrap_or_default(), options.limit.unwrap_or(100).clamp(1, 1000))
            .await
            .map_err(port_error)?;
        Ok(Array::from_items(entries.into_iter().filter_map(|e| serde_json::to_value(e).ok()).collect()))
    }
}

// ---- neocloud:cache -------------------------------------------------------------------------------------------

/// How `cache.set` writes.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Options)]
#[serde(default, deny_unknown_fields)]
pub struct SetOptions {
    /// Seconds to live.
    pub ex: Option<f64>,
    /// Milliseconds to live.
    pub px: Option<i64>,
    /// Only if the key doesn't exist.
    pub nx: bool,
    /// Only if the key exists.
    pub xx: bool,
    /// Return the previous value instead of `"OK"`.
    pub get: bool,
}

/// How `cache.zrange` reads.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Options)]
#[serde(default, deny_unknown_fields)]
pub struct RangeOptions {
    /// Highest score first.
    pub rev: bool,
    /// Interleave each member's score.
    pub withscores: bool,
    /// At most this many (`zrangebyscore`).
    pub limit: Option<i64>,
}

/// A cache value written by a script: text or a number (stored as Valkey writes it).
#[derive(mlua_ir::OneOf)]
pub enum CacheValue {
    /// Text.
    Text(String),
    /// A number.
    Number(f64),
}

impl CacheValue {
    fn text(self) -> String {
        match self {
            Self::Text(text) => text,
            Self::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{n:.0}"),
            Self::Number(n) => n.to_string(),
        }
    }
}

/// A reply as a script sees it: scalars as values, lists and maps as `lib:json` handles.
fn reply(value: Reply) -> Option<Node> {
    fn json(value: Reply) -> Value {
        match value {
            Reply::Nil => Value::Null,
            Reply::Int(n) => Value::from(n),
            Reply::Float(f) => Value::from(f),
            Reply::Str(s) => Value::from(s),
            Reply::Array(items) => Value::Array(items.into_iter().map(json).collect()),
            Reply::Map(pairs) => Value::Object(pairs.into_iter().map(|(k, v)| (k, Value::from(v))).collect()),
        }
    }
    node(json(value))
}

async fn run(lua: &Lua, command: Command) -> mlua::Result<Option<Node>> {
    let ctx = context(lua)?;
    Ok(reply(ctx.platform.cache.exec(&ctx.app, command).await.map_err(port_error)?))
}

#[mlua_ir::module("neocloud:cache")]
pub mod cache {
    use super::{CacheValue, Command, Node, RangeOptions, SetOptions, run};
    use neoc_vm::mlua::{self, Lua};
    use std::collections::BTreeMap;

    /// `GET`: the string at `key`, or `nil`.
    #[host("Wait")]
    pub async fn get(lua: Lua, key: String) -> mlua::Result<Option<Node>> {
        run(&lua, Command::Get(key)).await
    }

    /// `SET` with `ex`/`px`/`nx`/`xx`/`get`: `"OK"`, the previous value with `get`, or `nil` when `nx`/`xx` refused.
    #[host("Wait")]
    pub async fn set(lua: Lua, key: String, value: CacheValue, options: Option<SetOptions>) -> mlua::Result<Option<Node>> {
        let o = options.unwrap_or_default();
        let px = o.px.or_else(|| o.ex.map(|s| (s * 1000.0) as i64));
        run(&lua, Command::Set { key, value: value.text(), px, nx: o.nx, xx: o.xx, get: o.get }).await
    }

    /// `DEL`: how many of `keys` existed.
    #[host("Wait")]
    pub async fn del(lua: Lua, keys: mlua_ir::Variadic<String>) -> mlua::Result<Option<Node>> {
        run(&lua, Command::Del(keys.0)).await
    }

    /// `EXISTS`: how many of `keys` exist.
    #[host("Wait")]
    pub async fn exists(lua: Lua, keys: mlua_ir::Variadic<String>) -> mlua::Result<Option<Node>> {
        run(&lua, Command::Exists(keys.0)).await
    }

    /// `INCRBY` (by 1 when `by` is not given): the new value.
    #[host("Wait")]
    pub async fn incr(lua: Lua, key: String, by: Option<i64>) -> mlua::Result<Option<Node>> {
        run(&lua, Command::IncrBy(key, by.unwrap_or(1))).await
    }

    /// `DECRBY` (by 1 when `by` is not given): the new value.
    #[host("Wait")]
    pub async fn decr(lua: Lua, key: String, by: Option<i64>) -> mlua::Result<Option<Node>> {
        run(&lua, Command::IncrBy(key, -by.unwrap_or(1))).await
    }

    /// `EXPIRE`: 1 if the key exists.
    #[host("Wait")]
    pub async fn expire(lua: Lua, key: String, seconds: f64) -> mlua::Result<Option<Node>> {
        run(&lua, Command::PExpire(key, (seconds * 1000.0) as i64)).await
    }

    /// `TTL`: seconds left, -1 without expiry, -2 when missing.
    #[host("Wait")]
    pub async fn ttl(lua: Lua, key: String) -> mlua::Result<Option<Node>> {
        let ms = run(&lua, Command::PTtl(key)).await?;
        Ok(match ms {
            Some(Node::Number(ms)) if ms >= 0.0 => Some(Node::Number(((ms + 500.0) / 1000.0).floor())),
            other => other,
        })
    }

    /// `HSET` with a map of fields: how many fields were new.
    #[host("Wait")]
    pub async fn hset(lua: Lua, key: String, fields: BTreeMap<String, String>) -> mlua::Result<Option<Node>> {
        run(&lua, Command::HSet(key, fields.into_iter().collect())).await
    }

    /// `HGET`: one field, or `nil`.
    #[host("Wait")]
    pub async fn hget(lua: Lua, key: String, field: String) -> mlua::Result<Option<Node>> {
        run(&lua, Command::HGet(key, field)).await
    }

    /// `HDEL`: how many fields were removed.
    #[host("Wait")]
    pub async fn hdel(lua: Lua, key: String, fields: mlua_ir::Variadic<String>) -> mlua::Result<Option<Node>> {
        run(&lua, Command::HDel(key, fields.0)).await
    }

    /// `HGETALL`: every field, as one `lib:json` object.
    #[host("Wait")]
    pub async fn hgetall(lua: Lua, key: String) -> mlua::Result<Option<Node>> {
        run(&lua, Command::HGetAll(key)).await
    }

    /// `HINCRBY`: the field's new value.
    #[host("Wait")]
    pub async fn hincrby(lua: Lua, key: String, field: String, by: i64) -> mlua::Result<Option<Node>> {
        run(&lua, Command::HIncrBy(key, field, by)).await
    }

    /// `ZADD` one member: 1 if it was new.
    #[host("Wait")]
    pub async fn zadd(lua: Lua, key: String, score: f64, member: String) -> mlua::Result<Option<Node>> {
        run(&lua, Command::ZAdd(key, vec![(score, member)])).await
    }

    /// `ZSCORE`: the member's score, or `nil`.
    #[host("Wait")]
    pub async fn zscore(lua: Lua, key: String, member: String) -> mlua::Result<Option<Node>> {
        run(&lua, Command::ZScore(key, member)).await
    }

    /// `ZREM`: how many members were removed.
    #[host("Wait")]
    pub async fn zrem(lua: Lua, key: String, members: mlua_ir::Variadic<String>) -> mlua::Result<Option<Node>> {
        run(&lua, Command::ZRem(key, members.0)).await
    }

    /// `ZCARD`: how many members.
    #[host("Wait")]
    pub async fn zcard(lua: Lua, key: String) -> mlua::Result<Option<Node>> {
        run(&lua, Command::ZCard(key)).await
    }

    /// `ZRANGE` by rank (negative counts from the end), as one `lib:json` array.
    #[host("Wait")]
    pub async fn zrange(lua: Lua, key: String, start: i64, stop: i64, options: Option<RangeOptions>) -> mlua::Result<Option<Node>> {
        let o = options.unwrap_or_default();
        run(&lua, Command::ZRange { key, start, stop, rev: o.rev, with_scores: o.withscores }).await
    }

    /// `ZRANGE … BYSCORE` (inclusive), as one `lib:json` array.
    #[host("Wait")]
    pub async fn zrangebyscore(lua: Lua, key: String, min: f64, max: f64, options: Option<RangeOptions>) -> mlua::Result<Option<Node>> {
        let o = options.unwrap_or_default();
        run(&lua, Command::ZRangeByScore { key, min, max, limit: o.limit }).await
    }

    /// Take a lock for `ttl` seconds (`SET key 1 PX … NX`): `true` if this call got it.
    #[host("Wait")]
    pub async fn lock(lua: Lua, key: String, ttl: Option<f64>) -> mlua::Result<bool> {
        let px = (ttl.unwrap_or(30.0) * 1000.0) as i64;
        let got = run(&lua, Command::Set { key, value: "1".into(), px: Some(px), nx: true, xx: false, get: false }).await?;
        Ok(got.is_some())
    }

    /// Release a lock: `true` if it was held.
    #[host("Wait")]
    pub async fn unlock(lua: Lua, key: String) -> mlua::Result<bool> {
        Ok(matches!(run(&lua, Command::Del(vec![key])).await?, Some(Node::Number(n)) if n > 0.0))
    }

    /// A fixed-window rate limit: `true` while at most `limit` calls happened in the current `window` seconds; and
    /// how many remain.
    #[host("Wait")]
    pub async fn rate_limit(lua: Lua, key: String, limit: i64, window: f64) -> mlua::Result<(bool, i64)> {
        let count = match run(&lua, Command::IncrBy(key.clone(), 1)).await? {
            Some(Node::Number(n)) => n as i64,
            _ => 0,
        };
        if count == 1 {
            run(&lua, Command::PExpire(key, (window * 1000.0) as i64)).await?;
        }
        Ok((count <= limit, (limit - count).max(0)))
    }
}

// ---- neocloud:sql ---------------------------------------------------------------------------------------------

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
    SqlParam = "a value bound to a positional parameter: a string, number, boolean, nil, or a table stored as JSON"
);

fn params(given: Option<Vec<mlua_ir::Unknown<SqlParam>>>) -> Vec<Value> {
    given.unwrap_or_default().into_iter().map(|p| p.value).collect()
}

#[mlua_ir::module("neocloud:sql")]
pub mod sql {
    use super::{Array, BatchStatements, Node, SqlParam, Statement, context, node, params, port_error};
    use mlua_ir::Unknown;
    use neoc_vm::mlua::{self, Lua};

    /// Rows of a query (or a statement with `RETURNING`) as one `lib:json` array of row objects, in the app's own
    /// schema.
    #[host("Wait")]
    pub async fn query(lua: Lua, sql: String, parameters: Option<Vec<Unknown<SqlParam>>>) -> mlua::Result<Option<Node>> {
        let ctx = context(&lua)?;
        Ok(node(ctx.platform.sql.query(&ctx.app, &sql, params(parameters)).await.map_err(port_error)?))
    }

    /// Run a statement; returns how many rows it changed.
    #[host("Wait")]
    pub async fn exec(lua: Lua, sql: String, parameters: Option<Vec<Unknown<SqlParam>>>) -> mlua::Result<u64> {
        let ctx = context(&lua)?;
        let result = ctx.platform.sql.exec(&ctx.app, &sql, params(parameters)).await.map_err(port_error)?;
        Ok(result.get("rows_affected").and_then(serde_json::Value::as_u64).unwrap_or(0))
    }

    /// Statements in one transaction (all apply or none do); one result each, as one `lib:json` array.
    #[host("Wait")]
    pub async fn batch(lua: Lua, statements: Unknown<BatchStatements>) -> mlua::Result<Array> {
        let ctx = context(&lua)?;
        let statements: Vec<Statement> = serde_json::from_value(statements.value)
            .map_err(|e| mlua::Error::runtime(format!("sql.batch: {e}")))?;
        let statements = statements.into_iter().map(|s| (s.sql, s.params, s.rows)).collect();
        let result = ctx.platform.sql.batch(&ctx.app, statements).await.map_err(port_error)?;
        Ok(Array::from_items(result.as_array().cloned().unwrap_or_default()))
    }
}

// ---- neocloud:queue -------------------------------------------------------------------------------------------

/// How `queue.send` sends.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Options)]
#[serde(default, deny_unknown_fields)]
pub struct SendOptions {
    /// Seconds before the message may be delivered (at most a day).
    pub delay: Option<f64>,
}

/// A delivered message: a handle. Return from the handler to acknowledge it; raise to retry it.
#[derive(Clone, Debug, Object)]
#[shape(module = "neocloud:queue")]
pub struct Message {
    pub id: i64,
    pub queue: String,
    pub attempts: i32,
    pub body: Arc<Value>,
}

#[mlua_ir::object(module = "neocloud:queue")]
impl Message {
    /// The message's id.
    #[get]
    pub fn id(&self) -> i64 {
        self.id
    }

    /// The queue it came from.
    #[get]
    pub fn queue(&self) -> String {
        self.queue.clone()
    }

    /// Deliveries so far, this one included.
    #[get]
    pub fn attempts(&self) -> i32 {
        self.attempts
    }

    /// The body: a scalar or a `lib:json` handle.
    pub fn body(&self) -> Option<Node> {
        node((*self.body).clone())
    }
}

#[mlua_ir::module("neocloud:queue")]
pub mod queue {
    use super::{Input, Message, SendOptions, context, port_error};
    use mlua_ir::Callback;
    use neoc_vm::mlua::{self, Lua};

    /// Send `body` (a handle or plain data) to one of the app's queues; returns the message id.
    #[host("Wait")]
    pub async fn send(lua: Lua, name: String, body: Input, options: Option<SendOptions>) -> mlua::Result<i64> {
        if !crate::bundle::valid_name(&name) {
            return Err(mlua::Error::runtime(format!("queue `{name}`: use letters, digits, - and _")));
        }
        let ctx = context(&lua)?;
        let delay = options.and_then(|o| o.delay).unwrap_or(0.0).clamp(0.0, 86_400.0);
        ctx.platform.queue.send(&ctx.app, &name, body.into_value(), delay).await.map_err(port_error)
    }

    /// Consume a queue: `fn(message)` returns to acknowledge, or raises to retry with backoff (dead-lettered after
    /// the queue's `max_retries`).
    pub fn on_message(lua: &Lua, name: String, handler: Callback<fn(message: Message)>) -> mlua::Result<()> {
        context(lua)?.handlers.lock().messages.insert(name, handler.into_function());
        Ok(())
    }
}

// ---- neocloud:cron, env, node ---------------------------------------------------------------------------------

#[mlua_ir::module("neocloud:cron")]
pub mod cron {
    use super::context;
    use mlua_ir::Callback;
    use neoc_vm::mlua::{self, Lua};

    /// Run on the app's `crons`: `fn(cron, scheduled_time)`; exactly one node runs each occurrence.
    pub fn on_schedule(lua: &Lua, handler: Callback<fn(cron: String, scheduled_time: i64)>) -> mlua::Result<()> {
        context(lua)?.handlers.lock().schedule = Some(handler.into_function());
        Ok(())
    }
}

#[mlua_ir::module("neocloud:env")]
pub mod env {
    use super::context;
    use neoc_vm::mlua::{self, Lua};

    /// A variable or secret by name, or `nil`.
    pub fn get(lua: &Lua, name: String) -> mlua::Result<Option<String>> {
        Ok(context(lua)?.env.get(&name).cloned())
    }
}

#[mlua_ir::module("neocloud:node")]
pub mod node_info {
    use super::context;
    use neoc_vm::mlua::{self, Lua};

    /// The node running this VM.
    pub fn name(lua: &Lua) -> mlua::Result<String> {
        Ok(context(lua)?.platform.node.clone())
    }

    /// The app's name.
    pub fn app(lua: &Lua) -> mlua::Result<String> {
        Ok(context(lua)?.app.clone())
    }

    /// The revision this VM runs.
    pub fn revision(lua: &Lua) -> mlua::Result<String> {
        Ok(context(lua)?.revision.clone())
    }
}

/// The platform modules, for the allowlist.
pub const PLATFORM: &[&str] = &[
    "neocloud:http",
    "neocloud:kv",
    "neocloud:cache",
    "neocloud:sql",
    "neocloud:queue",
    "neocloud:cron",
    "neocloud:env",
    "neocloud:node",
];
