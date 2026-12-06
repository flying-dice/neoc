//! The cache port's Postgres adapter: `UNLOGGED` tables; each command is one statement.

use neocloud_ports::{BoxFuture, CachePort, Command, PortResult, Reply};
use sqlx::{PgPool, Row};

// ---- postgres ----------------------------------------------------------------------------------------------------

pub struct PostgresCache(PgPool);

impl PostgresCache {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self(pool)
    }
}

/// Dynamic SQL built only from constants and validated names (never from request input), so it's safe to send.
macro_rules! safe {
    ($($t:tt)*) => { sqlx::AssertSqlSafe(format!($($t)*)) };
}

/// A TTL in milliseconds as a float for `make_interval`; far below the 2^52 a double holds exactly.
#[allow(clippy::cast_precision_loss)]
fn as_f64(ms: i64) -> f64 {
    ms as f64
}

const LIVE: &str = "(expires_at IS NULL OR expires_at > now())";

impl CachePort for PostgresCache {
    fn name(&self) -> &'static str {
        "postgres"
    }

    fn purge<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async move {
            for table in ["cache_strings", "cache_hashes", "cache_zsets"] {
                sqlx::query(safe!("DELETE FROM {table} WHERE app = $1 OR starts_with(app, $1 || '.')"))
                    .bind(app)
                    .execute(&self.0)
                    .await?;
            }
            Ok(())
        })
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
                    row.map(|row| row.try_get(0)).transpose()?.map_or(Reply::Nil, Reply::Str)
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
                    .map(|row| row.try_get(0)).transpose()?;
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
                        .bind(px.map(as_f64))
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
                        let mut distinct: Vec<String> = rows.into_iter().map(|r| r.try_get(0)).collect::<Result<_, _>>()?;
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
                    .map(|row| row.try_get(0)).transpose()?;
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
                    .bind(as_f64(ms))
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
                        Some(row) => Reply::Int(row.try_get::<Option<i64>, _>(0)?.map_or(-1, |ms| ms.max(0))),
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
                        .try_get(0)?;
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
                    .map(|row| row.try_get(0)).transpose()?.map_or(Reply::Nil, Reply::Str),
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
                        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
                        .collect::<Result<_, sqlx::Error>>()?,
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
                    Reply::Int(row.try_get(0)?)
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
                        .try_get(0)?;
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
                    .map(|row| row.try_get(0)).transpose()?.map_or(Reply::Nil, Reply::Float),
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
                    sqlx::query("SELECT count(*) FROM cache_zsets WHERE app = $1 AND key = $2").bind(app).bind(&key).fetch_one(db).await?.try_get(0)?,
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
                    let all: Vec<(String, f64)> = rows.into_iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect::<Result<_, sqlx::Error>>()?;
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
                    .map(|row| Ok(Reply::Str(row.try_get(0)?)))
                    .collect::<Result<_, sqlx::Error>>()?,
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
