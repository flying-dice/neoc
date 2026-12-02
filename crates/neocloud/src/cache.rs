//! The cache port: a Valkey-shaped command subset (`neocloud:cache`), with two adapters.
//!
//! - `postgres` (default): `UNLOGGED` tables; each command is one statement.
//! - `valkey`: the same commands sent to Valkey, every key prefixed `nc:<app>:` so apps stay isolated.
//!
//! A command is in the subset only when both adapters give it the same semantics; `tests/` and
//! `scripts/conformance.ts` check that against both. Durability is the same contract on both: a cache may lose data.
//! Expiry (`ex`, `px`, `expire`, `ttl`) applies to string keys in this version.

use crate::ports::{BoxFuture, PortResult};
use serde::Serialize;
use sqlx::{PgPool, Row};

#[derive(Clone, Debug)]
pub enum Command {
    Get(String),
    Set { key: String, value: String, px: Option<i64>, nx: bool, xx: bool, get: bool },
    Del(Vec<String>),
    Exists(Vec<String>),
    IncrBy(String, i64),
    PExpire(String, i64),
    PTtl(String),
    HSet(String, Vec<(String, String)>),
    HGet(String, String),
    HDel(String, Vec<String>),
    HGetAll(String),
    HIncrBy(String, String, i64),
    ZAdd(String, Vec<(f64, String)>),
    ZScore(String, String),
    ZRem(String, Vec<String>),
    ZCard(String),
    /// By rank, inclusive, negative counts from the end; `rev` for descending.
    ZRange { key: String, start: i64, stop: i64, rev: bool, with_scores: bool },
    ZRangeByScore { key: String, min: f64, max: f64, limit: Option<i64> },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Reply {
    Nil,
    Int(i64),
    Float(f64),
    Str(String),
    Array(Vec<Reply>),
    Map(Vec<(String, String)>),
}

pub trait CachePort: Send + Sync {
    fn name(&self) -> &'static str;
    fn exec<'a>(&'a self, app: &'a str, command: Command) -> BoxFuture<'a, PortResult<Reply>>;
    fn sweep(&self) -> BoxFuture<'_, PortResult<u64>> {
        Box::pin(async { Ok(0) })
    }
}

// ---- postgres ----------------------------------------------------------------------------------------------------

pub struct PostgresCache(pub PgPool);


/// Dynamic SQL built only from constants and validated names (never from request input), so it's safe to send.
macro_rules! safe {
    ($($t:tt)*) => { sqlx::AssertSqlSafe(format!($($t)*)) };
}

const LIVE: &str = "(expires_at IS NULL OR expires_at > now())";

impl CachePort for PostgresCache {
    fn name(&self) -> &'static str {
        "postgres"
    }

    #[allow(clippy::too_many_lines)] // one arm per command reads better than a dozen tiny functions
    fn exec<'a>(&'a self, app: &'a str, command: Command) -> BoxFuture<'a, PortResult<Reply>> {
        Box::pin(async move {
            let db = &self.0;
            Ok(match command {
                Command::Get(key) => {
                    let row = sqlx::query(safe!("SELECT value FROM cache_strings WHERE app = $1 AND key = $2 AND {LIVE}"))
                        .bind(app)
                        .bind(&key)
                        .fetch_optional(db)
                        .await?;
                    row.map_or(Reply::Nil, |row| Reply::Str(row.get(0)))
                }
                Command::Set { key, value, px, nx, xx, get } => {
                    let mut tx = db.begin().await?;
                    let old: Option<String> = sqlx::query(safe!(
                        "SELECT value FROM cache_strings WHERE app = $1 AND key = $2 AND {LIVE} FOR UPDATE"
                    ))
                    .bind(app)
                    .bind(&key)
                    .fetch_optional(&mut *tx)
                    .await?
                    .map(|row| row.get(0));
                    let allowed = !(nx && old.is_some() || xx && old.is_none());
                    if allowed {
                        sqlx::query(
                            "INSERT INTO cache_strings (app, key, value, expires_at) \
                             VALUES ($1, $2, $3, now() + make_interval(secs => $4::float8 / 1000)) \
                             ON CONFLICT (app, key) DO UPDATE SET value = excluded.value, expires_at = excluded.expires_at",
                        )
                        .bind(app)
                        .bind(&key)
                        .bind(&value)
                        .bind(px.map(|ms| ms as f64))
                        .execute(&mut *tx)
                        .await?;
                    }
                    tx.commit().await?;
                    match (get, allowed) {
                        (true, _) => old.map_or(Reply::Nil, Reply::Str),
                        (false, true) => Reply::Str("OK".into()),
                        (false, false) => Reply::Nil,
                    }
                }
                Command::Del(keys) => {
                    let mut removed = 0;
                    for table in ["cache_strings", "cache_hashes", "cache_zsets"] {
                        let sql = if table == "cache_strings" {
                            format!("DELETE FROM {table} WHERE app = $1 AND key = ANY($2) AND {LIVE} RETURNING key")
                        } else {
                            format!("DELETE FROM {table} WHERE app = $1 AND key = ANY($2) RETURNING key")
                        };
                        let rows = sqlx::query(sqlx::AssertSqlSafe(sql.clone())).bind(app).bind(&keys).fetch_all(db).await?;
                        let mut distinct: Vec<String> = rows.into_iter().map(|r| r.get(0)).collect();
                        distinct.sort();
                        distinct.dedup();
                        removed += distinct.len();
                    }
                    // an expired string that was still in the table counts as absent
                    sqlx::query("DELETE FROM cache_strings WHERE app = $1 AND key = ANY($2)").bind(app).bind(&keys).execute(db).await?;
                    Reply::Int(i64::try_from(removed).unwrap_or(i64::MAX))
                }
                Command::Exists(keys) => {
                    let mut count = 0;
                    for key in &keys {
                        let found = sqlx::query(safe!(
                            "SELECT 1 FROM cache_strings WHERE app = $1 AND key = $2 AND {LIVE} \
                             UNION ALL SELECT 1 FROM cache_hashes WHERE app = $1 AND key = $2 \
                             UNION ALL SELECT 1 FROM cache_zsets WHERE app = $1 AND key = $2 LIMIT 1"
                        ))
                        .bind(app)
                        .bind(key)
                        .fetch_optional(db)
                        .await?
                        .is_some();
                        count += i64::from(found);
                    }
                    Reply::Int(count)
                }
                Command::IncrBy(key, by) => {
                    let mut tx = db.begin().await?;
                    let old: Option<String> = sqlx::query(safe!(
                        "SELECT value FROM cache_strings WHERE app = $1 AND key = $2 AND {LIVE} FOR UPDATE"
                    ))
                    .bind(app)
                    .bind(&key)
                    .fetch_optional(&mut *tx)
                    .await?
                    .map(|row| row.get(0));
                    let current = match old.as_deref() {
                        None => 0,
                        Some(text) => text.parse::<i64>().map_err(|_| anyhow::anyhow!("ERR value is not an integer or out of range"))?,
                    };
                    let next = current.checked_add(by).ok_or_else(|| anyhow::anyhow!("ERR increment or decrement would overflow"))?;
                    // incrementing keeps an existing expiry, as Valkey does
                    sqlx::query(
                        "INSERT INTO cache_strings (app, key, value) VALUES ($1, $2, $3) \
                         ON CONFLICT (app, key) DO UPDATE SET value = excluded.value, \
                         expires_at = CASE WHEN cache_strings.expires_at IS NOT NULL AND cache_strings.expires_at <= now() \
                                           THEN NULL ELSE cache_strings.expires_at END",
                    )
                    .bind(app)
                    .bind(&key)
                    .bind(next.to_string())
                    .execute(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    Reply::Int(next)
                }
                Command::PExpire(key, ms) => {
                    let done = sqlx::query(safe!(
                        "UPDATE cache_strings SET expires_at = now() + make_interval(secs => $3::float8 / 1000) \
                         WHERE app = $1 AND key = $2 AND {LIVE}"
                    ))
                    .bind(app)
                    .bind(&key)
                    .bind(ms as f64)
                    .execute(db)
                    .await?
                    .rows_affected();
                    Reply::Int(i64::from(done > 0))
                }
                Command::PTtl(key) => {
                    let row = sqlx::query(safe!(
                        "SELECT (extract(epoch from expires_at - now()) * 1000)::bigint FROM cache_strings \
                         WHERE app = $1 AND key = $2 AND {LIVE}"
                    ))
                    .bind(app)
                    .bind(&key)
                    .fetch_optional(db)
                    .await?;
                    match row {
                        None => Reply::Int(-2),
                        Some(row) => Reply::Int(row.get::<Option<i64>, _>(0).map_or(-1, |ms| ms.max(0))),
                    }
                }
                Command::HSet(key, pairs) => {
                    let mut added = 0;
                    for (field, value) in pairs {
                        let inserted: bool = sqlx::query(
                            "INSERT INTO cache_hashes (app, key, field, value) VALUES ($1, $2, $3, $4) \
                             ON CONFLICT (app, key, field) DO UPDATE SET value = excluded.value RETURNING (xmax = 0)",
                        )
                        .bind(app)
                        .bind(&key)
                        .bind(&field)
                        .bind(&value)
                        .fetch_one(db)
                        .await?
                        .get(0);
                        added += i64::from(inserted);
                    }
                    Reply::Int(added)
                }
                Command::HGet(key, field) => sqlx::query("SELECT value FROM cache_hashes WHERE app = $1 AND key = $2 AND field = $3")
                    .bind(app)
                    .bind(&key)
                    .bind(&field)
                    .fetch_optional(db)
                    .await?
                    .map_or(Reply::Nil, |row| Reply::Str(row.get(0))),
                Command::HDel(key, fields) => Reply::Int(
                    i64::try_from(
                        sqlx::query("DELETE FROM cache_hashes WHERE app = $1 AND key = $2 AND field = ANY($3)")
                            .bind(app)
                            .bind(&key)
                            .bind(&fields)
                            .execute(db)
                            .await?
                            .rows_affected(),
                    )
                    .unwrap_or(i64::MAX),
                ),
                Command::HGetAll(key) => Reply::Map(
                    sqlx::query("SELECT field, value FROM cache_hashes WHERE app = $1 AND key = $2 ORDER BY field")
                        .bind(app)
                        .bind(&key)
                        .fetch_all(db)
                        .await?
                        .into_iter()
                        .map(|row| (row.get(0), row.get(1)))
                        .collect(),
                ),
                Command::HIncrBy(key, field, by) => {
                    let row = sqlx::query(
                        "INSERT INTO cache_hashes (app, key, field, value) VALUES ($1, $2, $3, $4::text) \
                         ON CONFLICT (app, key, field) DO UPDATE SET value = (cache_hashes.value::bigint + $4)::text \
                         RETURNING value::bigint",
                    )
                    .bind(app)
                    .bind(&key)
                    .bind(&field)
                    .bind(by)
                    .fetch_one(db)
                    .await
                    .map_err(|_| anyhow::anyhow!("ERR hash value is not an integer"))?;
                    Reply::Int(row.get(0))
                }
                Command::ZAdd(key, members) => {
                    let mut added = 0;
                    for (score, member) in members {
                        let inserted: bool = sqlx::query(
                            "INSERT INTO cache_zsets (app, key, member, score) VALUES ($1, $2, $3, $4) \
                             ON CONFLICT (app, key, member) DO UPDATE SET score = excluded.score RETURNING (xmax = 0)",
                        )
                        .bind(app)
                        .bind(&key)
                        .bind(&member)
                        .bind(score)
                        .fetch_one(db)
                        .await?
                        .get(0);
                        added += i64::from(inserted);
                    }
                    Reply::Int(added)
                }
                Command::ZScore(key, member) => sqlx::query("SELECT score FROM cache_zsets WHERE app = $1 AND key = $2 AND member = $3")
                    .bind(app)
                    .bind(&key)
                    .bind(&member)
                    .fetch_optional(db)
                    .await?
                    .map_or(Reply::Nil, |row| Reply::Float(row.get(0))),
                Command::ZRem(key, members) => Reply::Int(
                    i64::try_from(
                        sqlx::query("DELETE FROM cache_zsets WHERE app = $1 AND key = $2 AND member = ANY($3)")
                            .bind(app)
                            .bind(&key)
                            .bind(&members)
                            .execute(db)
                            .await?
                            .rows_affected(),
                    )
                    .unwrap_or(i64::MAX),
                ),
                Command::ZCard(key) => Reply::Int(
                    sqlx::query("SELECT count(*) FROM cache_zsets WHERE app = $1 AND key = $2").bind(app).bind(&key).fetch_one(db).await?.get(0),
                ),
                Command::ZRange { key, start, stop, rev, with_scores } => {
                    let rows = sqlx::query(safe!(
                        "SELECT member, score FROM cache_zsets WHERE app = $1 AND key = $2 ORDER BY score {0}, member {0}",
                        if rev { "DESC" } else { "ASC" }
                    ))
                    .bind(app)
                    .bind(&key)
                    .fetch_all(db)
                    .await?;
                    let all: Vec<(String, f64)> = rows.into_iter().map(|row| (row.get(0), row.get(1))).collect();
                    let len = i64::try_from(all.len()).unwrap_or(i64::MAX);
                    let norm = |i: i64| if i < 0 { (len + i).max(0) } else { i };
                    let (from, to) = (norm(start), norm(stop).min(len - 1));
                    let mut out = Vec::new();
                    if from <= to {
                        for (member, score) in all.into_iter().skip(usize::try_from(from).unwrap_or(0)).take(usize::try_from(to - from + 1).unwrap_or(0)) {
                            out.push(Reply::Str(member));
                            if with_scores {
                                out.push(Reply::Float(score));
                            }
                        }
                    }
                    Reply::Array(out)
                }
                Command::ZRangeByScore { key, min, max, limit } => Reply::Array(
                    sqlx::query(
                        "SELECT member FROM cache_zsets WHERE app = $1 AND key = $2 AND score >= $3 AND score <= $4 \
                         ORDER BY score, member LIMIT $5",
                    )
                    .bind(app)
                    .bind(&key)
                    .bind(min)
                    .bind(max)
                    .bind(limit.unwrap_or(i64::MAX))
                    .fetch_all(db)
                    .await?
                    .into_iter()
                    .map(|row| Reply::Str(row.get(0)))
                    .collect(),
                ),
            })
        })
    }

    fn sweep(&self) -> BoxFuture<'_, PortResult<u64>> {
        Box::pin(async move {
            Ok(sqlx::query(
                "DELETE FROM cache_strings WHERE ctid IN \
                 (SELECT ctid FROM cache_strings WHERE expires_at <= now() LIMIT 1000 FOR UPDATE SKIP LOCKED)",
            )
            .execute(&self.0)
            .await?
            .rows_affected())
        })
    }
}

// ---- valkey ------------------------------------------------------------------------------------------------------

pub struct ValkeyCache {
    connection: redis::aio::MultiplexedConnection,
}

impl ValkeyCache {
    pub async fn connect(url: &str) -> anyhow::Result<Self> {
        let client = redis::Client::open(url)?;
        let mut attempt = 0;
        loop {
            match client.get_multiplexed_async_connection().await {
                Ok(connection) => return Ok(Self { connection }),
                Err(error) if attempt < 30 => {
                    attempt += 1;
                    tracing::info!(%error, "waiting for Valkey");
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                }
                Err(error) => return Err(error.into()),
            }
        }
    }
}

fn reply(value: redis::Value) -> Reply {
    use redis::Value as V;
    match value {
        V::Nil => Reply::Nil,
        V::Int(n) => Reply::Int(n),
        V::Double(f) => Reply::Float(f),
        V::BulkString(bytes) => Reply::Str(String::from_utf8_lossy(&bytes).into_owned()),
        V::SimpleString(text) => Reply::Str(text),
        V::Okay => Reply::Str("OK".into()),
        V::Array(items) | V::Set(items) => Reply::Array(items.into_iter().map(reply).collect()),
        V::Map(pairs) => Reply::Map(
            pairs
                .into_iter()
                .map(|(k, v)| {
                    let text = |x: Reply| match x {
                        Reply::Str(s) => s,
                        other => format!("{other:?}"),
                    };
                    (text(reply(k)), text(reply(v)))
                })
                .collect(),
        ),
        V::Boolean(b) => Reply::Int(i64::from(b)),
        other => Reply::Str(format!("{other:?}")),
    }
}

/// Parse a score Valkey returned as text.
fn as_float(value: Reply) -> Reply {
    match value {
        Reply::Str(text) => text.parse().map_or(Reply::Str(text), Reply::Float),
        other => other,
    }
}

impl CachePort for ValkeyCache {
    fn name(&self) -> &'static str {
        "valkey"
    }

    fn exec<'a>(&'a self, app: &'a str, command: Command) -> BoxFuture<'a, PortResult<Reply>> {
        Box::pin(async move {
            let prefix = |key: &str| format!("nc:{app}:{key}");
            let mut cmd;
            match &command {
                Command::Get(key) => {
                    cmd = redis::cmd("GET");
                    cmd.arg(prefix(key));
                }
                Command::Set { key, value, px, nx, xx, get } => {
                    cmd = redis::cmd("SET");
                    cmd.arg(prefix(key)).arg(value);
                    if let Some(ms) = px {
                        cmd.arg("PX").arg(*ms);
                    }
                    if *nx {
                        cmd.arg("NX");
                    }
                    if *xx {
                        cmd.arg("XX");
                    }
                    if *get {
                        cmd.arg("GET");
                    }
                }
                Command::Del(keys) => {
                    cmd = redis::cmd("DEL");
                    for key in keys {
                        cmd.arg(prefix(key));
                    }
                }
                Command::Exists(keys) => {
                    cmd = redis::cmd("EXISTS");
                    for key in keys {
                        cmd.arg(prefix(key));
                    }
                }
                Command::IncrBy(key, by) => {
                    cmd = redis::cmd("INCRBY");
                    cmd.arg(prefix(key)).arg(*by);
                }
                Command::PExpire(key, ms) => {
                    cmd = redis::cmd("PEXPIRE");
                    cmd.arg(prefix(key)).arg(*ms);
                }
                Command::PTtl(key) => {
                    cmd = redis::cmd("PTTL");
                    cmd.arg(prefix(key));
                }
                Command::HSet(key, pairs) => {
                    cmd = redis::cmd("HSET");
                    cmd.arg(prefix(key));
                    for (field, value) in pairs {
                        cmd.arg(field).arg(value);
                    }
                }
                Command::HGet(key, field) => {
                    cmd = redis::cmd("HGET");
                    cmd.arg(prefix(key)).arg(field);
                }
                Command::HDel(key, fields) => {
                    cmd = redis::cmd("HDEL");
                    cmd.arg(prefix(key)).arg(fields);
                }
                Command::HGetAll(key) => {
                    cmd = redis::cmd("HGETALL");
                    cmd.arg(prefix(key));
                }
                Command::HIncrBy(key, field, by) => {
                    cmd = redis::cmd("HINCRBY");
                    cmd.arg(prefix(key)).arg(field).arg(*by);
                }
                Command::ZAdd(key, members) => {
                    cmd = redis::cmd("ZADD");
                    cmd.arg(prefix(key));
                    for (score, member) in members {
                        cmd.arg(*score).arg(member);
                    }
                }
                Command::ZScore(key, member) => {
                    cmd = redis::cmd("ZSCORE");
                    cmd.arg(prefix(key)).arg(member);
                }
                Command::ZRem(key, members) => {
                    cmd = redis::cmd("ZREM");
                    cmd.arg(prefix(key)).arg(members);
                }
                Command::ZCard(key) => {
                    cmd = redis::cmd("ZCARD");
                    cmd.arg(prefix(key));
                }
                Command::ZRange { key, start, stop, rev, with_scores } => {
                    cmd = redis::cmd("ZRANGE");
                    cmd.arg(prefix(key)).arg(*start).arg(*stop);
                    if *rev {
                        cmd.arg("REV");
                    }
                    if *with_scores {
                        cmd.arg("WITHSCORES");
                    }
                }
                Command::ZRangeByScore { key, min, max, limit } => {
                    cmd = redis::cmd("ZRANGE");
                    cmd.arg(prefix(key)).arg(*min).arg(*max).arg("BYSCORE");
                    if let Some(limit) = limit {
                        cmd.arg("LIMIT").arg(0).arg(*limit);
                    }
                }
            }
            let mut connection = self.connection.clone();
            let value: redis::Value = cmd.query_async(&mut connection).await?;
            let mut out = reply(value);
            // normalise the replies whose shape differs by protocol version
            match &command {
                Command::ZScore(..) => out = as_float(out),
                Command::ZRange { with_scores: true, .. } => {
                    if let Reply::Array(items) = out {
                        out = Reply::Array(
                            items
                                .into_iter()
                                .enumerate()
                                .map(|(i, item)| if i % 2 == 1 { as_float(item) } else { item })
                                .collect(),
                        );
                    }
                }
                Command::HGetAll(..) => {
                    if let Reply::Array(items) = out {
                        let mut pairs: Vec<(String, String)> = items
                            .chunks(2)
                            .filter_map(|pair| match pair {
                                [Reply::Str(k), Reply::Str(v)] => Some((k.clone(), v.clone())),
                                _ => None,
                            })
                            .collect();
                        pairs.sort();
                        out = Reply::Map(pairs);
                    } else if let Reply::Map(mut pairs) = out {
                        pairs.sort();
                        out = Reply::Map(pairs);
                    }
                }
                _ => {}
            }
            Ok(out)
        })
    }
}
