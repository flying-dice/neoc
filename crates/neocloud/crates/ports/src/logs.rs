//! The log sink: what an app prints or logs, its handler errors and the platform's events about it. A `Logs` handle
//! only queues a record (never on a request's path, dropped if the writer is far behind); the adapter that owns the
//! receiving end (Postgres, in `neocloud-store`) writes them in batches and fans them out to the telemetry sinks.

use serde::Serialize;
use tokio::sync::mpsc;

#[derive(Clone, Debug, Serialize)]
pub struct Record {
    pub app: String,
    pub revision: String,
    pub node: String,
    pub level: String,
    pub message: String,
    /// Unix seconds.
    pub at: f64,
}

#[derive(Clone)]
pub struct Logs {
    tx: mpsc::Sender<Record>,
}

impl Logs {
    /// A handle that queues onto `tx`; whoever holds the receiver writes the records.
    pub fn new(tx: mpsc::Sender<Record>) -> Self {
        Self { tx }
    }

    /// Queue a record; dropped (never blocking) if the writer is far behind.
    pub fn write(&self, app: &str, revision: &str, node: &str, level: &str, message: impl Into<String>) {
        let message: String = message.into();
        let message = if message.len() > 8192 {
            format!("{}…", &message[..message.floor_char_boundary(8192)])
        } else {
            message
        };
        let _ = self.tx.try_send(Record {
            app: app.to_owned(),
            revision: revision.to_owned(),
            node: node.to_owned(),
            level: level.to_owned(),
            message,
            at: crate::now_secs_f64(),
        });
    }
}
