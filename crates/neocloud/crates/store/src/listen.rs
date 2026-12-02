//! `LISTEN`/`NOTIFY`: how a change one node makes reaches every node.

use neocloud_ports::{BoxFuture, Changes};
use sqlx::postgres::PgListener;

/// A connection listening on channels. Dropped connections are the caller's to re-open ([`Store::listen`]).
///
/// [`Store::listen`]: crate::Store::listen
pub struct Listener(PgListener);

impl Listener {
    pub(crate) fn new(inner: PgListener) -> Self {
        Self(inner)
    }

    /// The payload of the next notification.
    pub async fn recv(&mut self) -> anyhow::Result<String> {
        Ok(self.0.recv().await?.payload().to_owned())
    }
}

impl Changes for Listener {
    fn next(&mut self) -> BoxFuture<'_, Option<String>> {
        Box::pin(async move { self.recv().await.ok() })
    }
}
