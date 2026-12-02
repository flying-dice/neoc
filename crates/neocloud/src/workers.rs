//! What every node runs in the background. Nothing here is a singleton: every node runs all of it, and the store
//! decides who does what (`SKIP LOCKED` for queues and sweeps, `ON CONFLICT` for cron occurrences).

use crate::{cron::Schedule, runtime::Runtime, store::CHANNEL, vm::CallError};
use sqlx::postgres::PgListener;
use std::{sync::Arc, time::Duration};

pub fn spawn_all(runtime: &Arc<Runtime>) {
    tokio::spawn(listen(runtime.clone()));
    tokio::spawn(refresh(runtime.clone()));
    tokio::spawn(evict(runtime.clone()));
    tokio::spawn(heartbeat(runtime.clone()));
    tokio::spawn(dispatch(runtime.clone()));
    tokio::spawn(cron(runtime.clone()));
    tokio::spawn(sweep(runtime.clone()));
}

/// Deploy announcements (`LISTEN neocloud_deploy`): swap the app if it's loaded here.
async fn listen(runtime: Arc<Runtime>) {
    loop {
        let result: anyhow::Result<()> = async {
            let mut listener = PgListener::connect_with(&runtime.store.pool).await?;
            listener.listen(CHANNEL).await?;
            tracing::info!("listening for deploy announcements");
            loop {
                let notification = listener.recv().await?;
                let app = notification.payload().to_owned();
                let runtime = runtime.clone();
                tokio::spawn(async move { runtime.on_announce(&app).await });
            }
        }
        .await;
        if let Err(error) = result {
            tracing::warn!(%error, "deploy listener lost; reconnecting");
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// The backstop for a missed announcement.
async fn refresh(runtime: Arc<Runtime>) {
    let mut every = tokio::time::interval(runtime.cfg.poll);
    loop {
        every.tick().await;
        if let Err(error) = runtime.refresh().await {
            tracing::warn!(%error, "refresh failed");
        }
    }
}

async fn evict(runtime: Arc<Runtime>) {
    let mut every = tokio::time::interval(Duration::from_secs(10));
    loop {
        every.tick().await;
        runtime.evict();
    }
}

async fn heartbeat(runtime: Arc<Runtime>) {
    let mut every = tokio::time::interval(Duration::from_secs(5));
    loop {
        every.tick().await;
        if let Err(error) = runtime.store.heartbeat(&runtime.cfg.node, runtime.summary()).await {
            tracing::warn!(%error, "heartbeat failed");
        }
    }
}

/// Queue consumer: claim due messages (hidden from other nodes for 30 s), deliver each to its app's `on_message`
/// handler, then ack, retry with backoff, or dead-letter.
async fn dispatch(runtime: Arc<Runtime>) {
    loop {
        let batch = match runtime.platform.queue.claim(10, 30.0).await {
            Ok(batch) => batch,
            Err(error) => {
                tracing::warn!(%error, "queue claim failed");
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
        };
        if batch.is_empty() {
            tokio::time::sleep(Duration::from_millis(500)).await;
            continue;
        }
        for message in batch {
            let queue = runtime.platform.queue.clone();
            let outcome = match runtime.get(&message.app).await {
                Ok(Some(loaded)) => match loaded.vm().deliver(&message).await {
                    Ok(()) => Ok(()),
                    Err(CallError::NoHandler(_)) => Err((true, "no consumer for this queue".to_owned())),
                    Err(CallError::Script(error)) => {
                        let exhausted = message.attempts > loaded.bundle.max_retries(&message.queue);
                        Err((exhausted, error))
                    }
                },
                Ok(None) => Err((true, "the app has no active deployment".to_owned())),
                // a load failure is the platform's, not the message's: try again shortly
                Err(error) => Err((false, error.to_string())),
            };
            let settled = match outcome {
                Ok(()) => queue.ack(message.id).await,
                Err((true, reason)) => {
                    tracing::warn!(app = %message.app, queue = %message.queue, id = message.id, %reason, "dead-lettered");
                    queue.dead_letter(&message, &reason).await
                }
                Err((false, reason)) => {
                    let backoff =
                        f64::from(2_i32.saturating_pow(u32::try_from(message.attempts).unwrap_or(0)).min(60));
                    tracing::info!(app = %message.app, queue = %message.queue, id = message.id, attempts = message.attempts, %reason, "retrying");
                    queue.retry(message.id, backoff).await
                }
            };
            if let Err(error) = settled {
                tracing::warn!(%error, id = message.id, "could not settle a message; it will be redelivered");
            }
        }
    }
}

/// Cron: every node wakes at each minute; for each due occurrence, exactly one node wins the claim and runs it.
async fn cron(runtime: Arc<Runtime>) {
    loop {
        let now = jiff::Timestamp::now();
        let into_minute = now.as_second().rem_euclid(60);
        tokio::time::sleep(Duration::from_secs(u64::try_from(61 - into_minute).unwrap_or(1))).await;
        let at = jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::UTC);
        let minute = at.timestamp().as_second().div_euclid(60);
        let scheduled = match runtime.store.scheduled().await {
            Ok(scheduled) => scheduled,
            Err(error) => {
                tracing::warn!(%error, "could not read schedules");
                continue;
            }
        };
        for (app, crons) in scheduled {
            for expression in crons {
                let Ok(schedule) = Schedule::parse(&expression) else { continue };
                if !schedule.matches(&at) {
                    continue;
                }
                match runtime.store.claim_cron(&app, &expression, minute, &runtime.cfg.node).await {
                    Ok(true) => {
                        let runtime = runtime.clone();
                        let (app, expression) = (app.clone(), expression.clone());
                        tokio::spawn(async move {
                            let result = match runtime.get(&app).await {
                                Ok(Some(loaded)) => loaded
                                    .vm()
                                    .schedule(&expression, minute * 60)
                                    .await
                                    .map_err(|e| e.to_string()),
                                Ok(None) => Ok(()),
                                Err(error) => Err(error.to_string()),
                            };
                            match result {
                                Ok(()) => tracing::info!(app, cron = %expression, "cron ran"),
                                Err(error) => tracing::warn!(app, cron = %expression, %error, "cron failed"),
                            }
                        });
                    }
                    Ok(false) => {} // another node won this occurrence
                    Err(error) => tracing::warn!(%error, "cron claim failed"),
                }
            }
        }
    }
}

async fn sweep(runtime: Arc<Runtime>) {
    let mut every = tokio::time::interval(Duration::from_secs(30));
    loop {
        every.tick().await;
        if let Err(error) = runtime.platform.kv.sweep().await {
            tracing::warn!(%error, "kv sweep failed");
        }
        if let Err(error) = runtime.platform.cache.sweep().await {
            tracing::warn!(%error, "cache sweep failed");
        }
        if let Err(error) = crate::logs::Logs::sweep(&runtime.store.pool, 7).await {
            tracing::warn!(%error, "log sweep failed");
        }
    }
}
