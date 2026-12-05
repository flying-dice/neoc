//! What every node runs in the background. Nothing here is a singleton: every node runs all of it, and the store
//! decides who does what (`SKIP LOCKED` for queues and sweeps, `ON CONFLICT` for cron occurrences).

use crate::runtime::Runtime;
use jiff::ZonedDateTime;
use neocloud_domain::cron::Schedule;
use neocloud_ports::Message;
use neocloud_sandbox::CallError;
use neocloud_store::CHANNEL;
use std::{sync::Arc, time::Duration};

/// Messages claimed per queue poll.
const CLAIM_BATCH: i64 = 10;
/// How long a claimed message stays hidden from other nodes.
const CLAIM_HIDDEN_SECS: f64 = 30.0;
/// The longest a failed message waits before its next delivery.
const MAX_BACKOFF_SECS: i32 = 60;
/// How long platform logs are kept.
const LOG_RETENTION_DAYS: i32 = 7;
/// How often the node reports itself, and sweeps expired data.
const HEARTBEAT_EVERY: Duration = Duration::from_secs(5);
const EVICT_EVERY: Duration = Duration::from_secs(10);
const SWEEP_EVERY: Duration = Duration::from_secs(30);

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
            let mut listener = runtime.store().listen(&[CHANNEL]).await?;
            tracing::info!("listening for deploy announcements");
            loop {
                let app = listener.recv().await?;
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
    let mut every = tokio::time::interval(runtime.settings().poll);
    loop {
        every.tick().await;
        if let Err(error) = runtime.refresh().await {
            tracing::warn!(%error, "refresh failed");
        }
    }
}

async fn evict(runtime: Arc<Runtime>) {
    let mut every = tokio::time::interval(EVICT_EVERY);
    loop {
        every.tick().await;
        runtime.evict();
    }
}

async fn heartbeat(runtime: Arc<Runtime>) {
    let mut every = tokio::time::interval(HEARTBEAT_EVERY);
    loop {
        every.tick().await;
        if let Err(error) = runtime
            .store()
            .heartbeat(&runtime.settings().node, runtime.summary(), &runtime.platform().native.names())
            .await
        {
            tracing::warn!(%error, "heartbeat failed");
        }
    }
}

/// How the queue consumer settles one delivery attempt.
#[derive(Debug, PartialEq)]
enum Settle {
    Ack,
    Retry { backoff_secs: f64 },
    DeadLetter,
}

/// Why a delivery attempt did not succeed.
#[derive(Debug)]
enum Failure {
    /// The app has no `on_message` handler: retrying cannot help.
    NoConsumer,
    /// The app has no active deployment: retrying cannot help.
    NoDeployment,
    /// The handler raised. The message's own fault, so it is retried until the queue's budget is spent.
    Script(String),
    /// The app could not be loaded. That is the platform's fault, not the message's: try again shortly.
    Platform(String),
}

impl Failure {
    fn reason(&self) -> String {
        match self {
            Self::NoConsumer => "no consumer for this queue".to_owned(),
            Self::NoDeployment => "the app has no active deployment".to_owned(),
            Self::Script(reason) | Self::Platform(reason) => reason.clone(),
        }
    }
}

/// The retry policy: what to do with a message after `attempts` deliveries, given the queue's `max_retries`. Backoff
/// doubles per attempt, to a minute.
fn disposition(outcome: &Result<(), Failure>, attempts: i32, max_retries: i32) -> Settle {
    let retry = || Settle::Retry {
        backoff_secs: f64::from(
            2_i32.saturating_pow(u32::try_from(attempts).unwrap_or(0)).min(MAX_BACKOFF_SECS),
        ),
    };
    match outcome {
        Ok(()) => Settle::Ack,
        Err(Failure::NoConsumer | Failure::NoDeployment) => Settle::DeadLetter,
        Err(Failure::Script(_)) if attempts > max_retries => Settle::DeadLetter,
        Err(Failure::Script(_) | Failure::Platform(_)) => retry(),
    }
}

/// Queue consumer: claim due messages (hidden from other nodes for `CLAIM_HIDDEN_SECS`), deliver each to its app's
/// `on_message` handler, then ack, retry with backoff, or dead-letter.
async fn dispatch(runtime: Arc<Runtime>) {
    loop {
        let batch = match runtime.platform().queue.claim(CLAIM_BATCH, CLAIM_HIDDEN_SECS).await {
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
            deliver_one(&runtime, &message).await;
        }
    }
}

/// Deliver one claimed message and settle it by the retry policy.
async fn deliver_one(runtime: &Runtime, message: &Message) {
    let queue = &runtime.platform().queue;
    let mut max_retries = 0;
    let outcome = match runtime.get(&message.app).await {
        Ok(Some(loaded)) => {
            max_retries = loaded.bundle.max_retries(&message.queue);
            match loaded.vm().deliver(message).await {
                Ok(()) => Ok(()),
                Err(CallError::NoHandler(_)) => Err(Failure::NoConsumer),
                Err(CallError::Script(error)) => Err(Failure::Script(error)),
            }
        }
        Ok(None) => Err(Failure::NoDeployment),
        Err(error) => Err(Failure::Platform(error.to_string())),
    };
    let reason = outcome.as_ref().err().map_or_else(String::new, Failure::reason);
    let settled = match disposition(&outcome, message.attempts, max_retries) {
        Settle::Ack => queue.ack(message.id).await,
        Settle::DeadLetter => {
            tracing::warn!(app = %message.app, queue = %message.queue, id = message.id, %reason, "dead-lettered");
            runtime.event(
                &message.app,
                "-",
                "warn",
                format!(
                    "message {} on {} was dead-lettered after {} attempts: {reason}",
                    message.id, message.queue, message.attempts
                ),
            );
            queue.dead_letter(message, &reason).await
        }
        Settle::Retry { backoff_secs } => {
            tracing::info!(app = %message.app, queue = %message.queue, id = message.id, attempts = message.attempts, %reason, "retrying");
            queue.retry(message.id, backoff_secs).await
        }
    };
    if let Err(error) = settled {
        tracing::warn!(%error, id = message.id, "could not settle a message; it will be redelivered");
    }
}

/// The (app, expression) pairs whose schedule matches the minute `at`. Expressions that don't parse never match.
fn due_crons(scheduled: &[(String, Vec<String>)], at: &ZonedDateTime) -> Vec<(String, String)> {
    scheduled
        .iter()
        .flat_map(|(app, crons)| crons.iter().map(move |expression| (app, expression)))
        .filter(|(_, expression)| Schedule::parse(expression).is_ok_and(|schedule| schedule.matches(at)))
        .map(|(app, expression)| (app.clone(), expression.clone()))
        .collect()
}

/// Cron: every node wakes at each minute; for each due occurrence, exactly one node wins the claim and runs it.
async fn cron(runtime: Arc<Runtime>) {
    loop {
        let into_minute = jiff::Timestamp::now().as_second().rem_euclid(60);
        tokio::time::sleep(Duration::from_secs(u64::try_from(61 - into_minute).unwrap_or(1))).await;
        let at = jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::UTC);
        let minute = at.timestamp().as_second().div_euclid(60);
        let scheduled = match runtime.store().scheduled().await {
            Ok(scheduled) => scheduled,
            Err(error) => {
                tracing::warn!(%error, "could not read schedules");
                continue;
            }
        };
        for (app, expression) in due_crons(&scheduled, &at) {
            match runtime.store().claim_cron(&app, &expression, minute, &runtime.settings().node).await {
                Ok(true) => {
                    tokio::spawn(run_cron(runtime.clone(), app, expression, minute));
                }
                Ok(false) => {} // another node won this occurrence
                Err(error) => tracing::warn!(%error, "cron claim failed"),
            }
        }
    }
}

/// Run one claimed cron occurrence on the app's handler, and report how it went.
async fn run_cron(runtime: Arc<Runtime>, app: String, expression: String, minute: i64) {
    let result = match runtime.get(&app).await {
        Ok(Some(loaded)) => loaded.vm().schedule(&expression, minute * 60).await.map_err(|e| e.to_string()),
        Ok(None) => Ok(()),
        Err(error) => Err(error.to_string()),
    };
    match result {
        Ok(()) => tracing::info!(app, cron = %expression, "cron ran"),
        Err(error) => {
            tracing::warn!(app, cron = %expression, %error, "cron failed");
            runtime.event(&app, "-", "warn", format!("cron {expression} failed: {error}"));
        }
    }
}

async fn sweep(runtime: Arc<Runtime>) {
    let mut every = tokio::time::interval(SWEEP_EVERY);
    loop {
        every.tick().await;
        if let Err(error) = runtime.platform().kv.sweep().await {
            tracing::warn!(%error, "kv sweep failed");
        }
        if let Err(error) = runtime.platform().cache.sweep().await {
            tracing::warn!(%error, "cache sweep failed");
        }
        if let Err(error) = runtime.store().sweep_logs(LOG_RETENTION_DAYS).await {
            tracing::warn!(%error, "log sweep failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delivered_message_is_acked() {
        assert_eq!(disposition(&Ok(()), 1, 3), Settle::Ack);
    }

    #[test]
    fn a_failing_handler_is_retried_with_doubling_backoff_until_its_budget_is_spent() {
        let failing = Err(Failure::Script("boom".into()));
        assert_eq!(disposition(&failing, 1, 3), Settle::Retry { backoff_secs: 2.0 });
        assert_eq!(disposition(&failing, 3, 3), Settle::Retry { backoff_secs: 8.0 });
        assert_eq!(disposition(&failing, 4, 3), Settle::DeadLetter);
        assert_eq!(disposition(&failing, 3, 20), Settle::Retry { backoff_secs: 8.0 });
        assert_eq!(disposition(&failing, 10, 20), Settle::Retry { backoff_secs: 60.0 });
    }

    #[test]
    fn what_retrying_cannot_fix_is_dead_lettered_and_a_platform_failure_is_always_retried() {
        assert_eq!(disposition(&Err(Failure::NoConsumer), 1, 3), Settle::DeadLetter);
        assert_eq!(disposition(&Err(Failure::NoDeployment), 1, 3), Settle::DeadLetter);
        assert_eq!(
            disposition(&Err(Failure::Platform("down".into())), 99, 0),
            Settle::Retry { backoff_secs: 60.0 }
        );
    }
}
