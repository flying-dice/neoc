//! Waiting for a backing service that is still starting (Postgres, Valkey, Kafka next to a node in one compose stack).

use std::{fmt::Display, future::Future, time::Duration};

/// Run `connect` until it succeeds, retrying once a second up to `retries` more times and logging `waiting for <what>`
/// each time; the last error is returned when it never does.
pub async fn retry_startup<T, E, F, Fut>(what: &str, retries: u32, mut connect: F) -> Result<T, E>
where
    E: Display,
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, E>>,
{
    let mut attempt = 0;
    loop {
        match connect().await {
            Ok(connected) => return Ok(connected),
            Err(error) if attempt < retries => {
                attempt += 1;
                tracing::info!(%error, "waiting for {what}");
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            Err(error) => return Err(error),
        }
    }
}
