//! The cache port's Valkey adapter: the same commands sent to Valkey, every key prefixed `nc:<app>:` so apps stay
//! isolated.

use neocloud_ports::{BoxFuture, CachePort, Command, PortResult, Reply};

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

/// A command with the app's prefixed key as its first argument.
fn on_key(name: &str, app: &str, key: &str) -> redis::Cmd {
    let mut cmd = redis::cmd(name);
    cmd.arg(format!("nc:{app}:{key}"));
    cmd
}

/// The Valkey command for `command`, every key prefixed with the app.
fn build(app: &str, command: &Command) -> redis::Cmd {
    match command {
        Command::Get(key) => on_key("GET", app, key),
        Command::Set { key, value, px, nx, xx, get } => {
            let mut cmd = on_key("SET", app, key);
            cmd.arg(value);
            if let Some(ms) = px {
                cmd.arg("PX").arg(*ms);
            }
            for (flag, name) in [(*nx, "NX"), (*xx, "XX"), (*get, "GET")] {
                if flag {
                    cmd.arg(name);
                }
            }
            cmd
        }
        Command::Del(keys) | Command::Exists(keys) => {
            let mut cmd = redis::cmd(if matches!(command, Command::Del(_)) { "DEL" } else { "EXISTS" });
            for key in keys {
                cmd.arg(format!("nc:{app}:{key}"));
            }
            cmd
        }
        Command::IncrBy(key, by) => {
            let mut cmd = on_key("INCRBY", app, key);
            cmd.arg(*by);
            cmd
        }
        Command::PExpire(key, ms) => {
            let mut cmd = on_key("PEXPIRE", app, key);
            cmd.arg(*ms);
            cmd
        }
        Command::PTtl(key) => on_key("PTTL", app, key),
        Command::HSet(key, pairs) => {
            let mut cmd = on_key("HSET", app, key);
            for (field, value) in pairs {
                cmd.arg(field).arg(value);
            }
            cmd
        }
        Command::HGet(key, field) => {
            let mut cmd = on_key("HGET", app, key);
            cmd.arg(field);
            cmd
        }
        Command::HDel(key, fields) => {
            let mut cmd = on_key("HDEL", app, key);
            cmd.arg(fields);
            cmd
        }
        Command::HGetAll(key) => on_key("HGETALL", app, key),
        Command::HIncrBy(key, field, by) => {
            let mut cmd = on_key("HINCRBY", app, key);
            cmd.arg(field).arg(*by);
            cmd
        }
        Command::ZAdd(key, members) => {
            let mut cmd = on_key("ZADD", app, key);
            for (score, member) in members {
                cmd.arg(*score).arg(member);
            }
            cmd
        }
        Command::ZScore(key, member) => {
            let mut cmd = on_key("ZSCORE", app, key);
            cmd.arg(member);
            cmd
        }
        Command::ZRem(key, members) => {
            let mut cmd = on_key("ZREM", app, key);
            cmd.arg(members);
            cmd
        }
        Command::ZCard(key) => on_key("ZCARD", app, key),
        Command::ZRange { key, start, stop, rev, with_scores } => {
            let mut cmd = on_key("ZRANGE", app, key);
            cmd.arg(*start).arg(*stop);
            for (flag, name) in [(*rev, "REV"), (*with_scores, "WITHSCORES")] {
                if flag {
                    cmd.arg(name);
                }
            }
            cmd
        }
        Command::ZRangeByScore { key, min, max, limit } => {
            let mut cmd = on_key("ZRANGE", app, key);
            cmd.arg(*min).arg(*max).arg("BYSCORE");
            if let Some(limit) = limit {
                cmd.arg("LIMIT").arg(0).arg(*limit);
            }
            cmd
        }
    }
}

/// Normalise the replies whose shape differs by protocol version.
fn normalise(command: &Command, out: Reply) -> Reply {
    match (command, out) {
        (Command::ZScore(..), out) => as_float(out),
        (Command::ZRange { with_scores: true, .. }, Reply::Array(items)) => Reply::Array(
            items
                .into_iter()
                .enumerate()
                .map(|(i, item)| if i % 2 == 1 { as_float(item) } else { item })
                .collect(),
        ),
        (Command::HGetAll(..), Reply::Array(items)) => {
            let mut pairs: Vec<(String, String)> = items
                .chunks(2)
                .filter_map(|pair| match pair {
                    [Reply::Str(k), Reply::Str(v)] => Some((k.clone(), v.clone())),
                    _ => None,
                })
                .collect();
            pairs.sort();
            Reply::Map(pairs)
        }
        (Command::HGetAll(..), Reply::Map(mut pairs)) => {
            pairs.sort();
            Reply::Map(pairs)
        }
        (_, out) => out,
    }
}

impl CachePort for ValkeyCache {
    fn name(&self) -> &'static str {
        "valkey"
    }

    fn exec<'a>(&'a self, app: &'a str, command: Command) -> BoxFuture<'a, PortResult<Reply>> {
        Box::pin(async move {
            let mut connection = self.connection.clone();
            let value: redis::Value = build(app, &command).query_async(&mut connection).await?;
            Ok(normalise(&command, reply(value)))
        })
    }

    fn purge<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async move {
            let mut connection = self.connection.clone();
            // the app's keys, and those of its named namespaces (`<app>.<name>`); app names hold no glob characters
            for pattern in [format!("nc:{app}:*"), format!("nc:{app}.*")] {
                let mut cursor = 0_u64;
                loop {
                    let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                        .arg(cursor)
                        .arg("MATCH")
                        .arg(&pattern)
                        .arg("COUNT")
                        .arg(500)
                        .query_async(&mut connection)
                        .await?;
                    if !keys.is_empty() {
                        redis::cmd("DEL").arg(&keys).query_async::<i64>(&mut connection).await?;
                    }
                    cursor = next;
                    if cursor == 0 {
                        break;
                    }
                }
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_prefixed_with_the_app() {
        let packed = String::from_utf8_lossy(&build("notes", &Command::Get("k".into())).get_packed_command())
            .into_owned();
        assert!(packed.contains("nc:notes:k"));
    }

    #[test]
    fn hash_replies_come_back_sorted_as_a_map() {
        let flat = Reply::Array(["b", "2", "a", "1"].map(|s| Reply::Str(s.into())).to_vec());
        let sorted = Reply::Map(vec![("a".into(), "1".into()), ("b".into(), "2".into())]);
        assert_eq!(normalise(&Command::HGetAll("h".into()), flat), sorted);
    }
}
