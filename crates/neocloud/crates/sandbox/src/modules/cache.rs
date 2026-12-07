//! `neocloud:cache`: the app's own cache keyspace, as Valkey commands.

use super::{context, json_handle, port_error};
use mlua_ir::Options;
use neoc_vm::mlua::{self, Lua};
use neoc_vm_lib_json::json::Node;
use neocloud_ports::{Command, Reply};
use serde::{Deserialize, Serialize};
use serde_json::Value;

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

/// Seconds as milliseconds, saturating at the `i64` ends (the float-to-int cast saturates, and a NaN becomes 0).
#[allow(clippy::cast_possible_truncation)]
fn millis(seconds: f64) -> i64 {
    (seconds * 1000.0) as i64
}

/// A reply number as a whole count, saturating like [`millis`].
#[allow(clippy::cast_possible_truncation)]
fn whole(number: f64) -> i64 {
    number as i64
}

/// A reply as a script sees it: scalars as values, lists and maps as `@neoc/json` handles.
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
    json_handle(json(value))
}

#[tracing::instrument(target = "neoc_perf", level = "trace", name = "cache.command", skip_all)]
async fn run(lua: &Lua, command: Command) -> mlua::Result<Option<Node>> {
    let ctx = context(lua)?;
    Ok(reply(ctx.platform.cache.exec(&ctx.app, command).await.map_err(port_error)?))
}

#[mlua_ir::module("neocloud:cache")]
pub mod api {
    use super::{CacheValue, Command, Node, RangeOptions, SetOptions, millis, run, whole};
    use neoc_vm::mlua::{self, Lua};
    use std::collections::BTreeMap;

    /// `GET`: the string at `key`, or `nil`.
    #[host("Wait")]
    pub async fn get(lua: Lua, key: String) -> mlua::Result<Option<Node>> {
        run(&lua, Command::Get(key)).await
    }

    /// `SET` with `ex`/`px`/`nx`/`xx`/`get`: `"OK"`, the previous value with `get`, or `nil` when `nx`/`xx` refused.
    #[host("Wait")]
    pub async fn set(
        lua: Lua,
        key: String,
        value: CacheValue,
        options: Option<SetOptions>,
    ) -> mlua::Result<Option<Node>> {
        let o = options.unwrap_or_default();
        let px = o.px.or_else(|| o.ex.map(millis));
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
        run(&lua, Command::PExpire(key, millis(seconds))).await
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
    pub async fn hdel(
        lua: Lua,
        key: String,
        fields: mlua_ir::Variadic<String>,
    ) -> mlua::Result<Option<Node>> {
        run(&lua, Command::HDel(key, fields.0)).await
    }

    /// `HGETALL`: every field, as one `@neoc/json` object.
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
    pub async fn zrem(
        lua: Lua,
        key: String,
        members: mlua_ir::Variadic<String>,
    ) -> mlua::Result<Option<Node>> {
        run(&lua, Command::ZRem(key, members.0)).await
    }

    /// `ZCARD`: how many members.
    #[host("Wait")]
    pub async fn zcard(lua: Lua, key: String) -> mlua::Result<Option<Node>> {
        run(&lua, Command::ZCard(key)).await
    }

    /// `ZRANGE` by rank (negative counts from the end), as one `@neoc/json` array.
    #[host("Wait")]
    pub async fn zrange(
        lua: Lua,
        key: String,
        start: i64,
        stop: i64,
        options: Option<RangeOptions>,
    ) -> mlua::Result<Option<Node>> {
        let o = options.unwrap_or_default();
        run(&lua, Command::ZRange { key, start, stop, rev: o.rev, with_scores: o.withscores }).await
    }

    /// `ZRANGE … BYSCORE` (inclusive), as one `@neoc/json` array.
    #[host("Wait")]
    pub async fn zrangebyscore(
        lua: Lua,
        key: String,
        min: f64,
        max: f64,
        options: Option<RangeOptions>,
    ) -> mlua::Result<Option<Node>> {
        let o = options.unwrap_or_default();
        run(&lua, Command::ZRangeByScore { key, min, max, limit: o.limit }).await
    }

    /// Take a lock for `ttl` seconds (`SET key 1 PX … NX`): `true` if this call got it.
    #[host("Wait")]
    pub async fn lock(lua: Lua, key: String, ttl: Option<f64>) -> mlua::Result<bool> {
        let px = millis(ttl.unwrap_or(30.0));
        let got =
            run(&lua, Command::Set { key, value: "1".into(), px: Some(px), nx: true, xx: false, get: false })
                .await?;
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
            Some(Node::Number(n)) => whole(n),
            _ => 0,
        };
        if count == 1 {
            run(&lua, Command::PExpire(key, millis(window))).await?;
        }
        Ok((count <= limit, limit.saturating_sub(count).max(0)))
    }
}
