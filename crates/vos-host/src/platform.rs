//! The operating-system implementations of the small infrastructure ports: wall clock and secure randomness;
//! and the name of the account the host runs as.

use std::{
    future::Future,
    time::{SystemTime, UNIX_EPOCH},
};
use vos_application::ports::{Clock, RandomSource};

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
    }
}

/// The OS random number generator.
pub struct OsRandom;

impl RandomSource for OsRandom {
    fn fill(&self, buf: &mut [u8]) {
        if let Err(e) = getrandom::fill(buf) {
            // Pairing codes and session tokens must never be predictable: if the OS cannot give us
            // randomness there is nothing safe to continue with.
            tracing::error!(error = %e, "the operating system random number generator failed");
            std::process::abort();
        }
    }
}

/// The name of the operating-system account the host runs as (`USERNAME` on Windows, `USER` elsewhere): what
/// the owner is called when the host makes them. `None` when neither is set.
#[must_use]
pub fn account_name() -> Option<String> {
    ["USERNAME", "USER"].iter().find_map(|key| std::env::var(key).ok().filter(|v| !v.trim().is_empty()))
}

/// Run `work` (a background task, or one step of one of the host's loops); a panic in it is logged at error level
/// under `name` instead of unwinding further, so a loop goes on to its next step and a task does not end unseen.
/// It is the last net: what a loop runs catches its own panics first where it can.
pub(crate) async fn logged(name: &'static str, work: impl Future<Output = ()>) {
    if let Err(message) = vos_application::panics::caught(work).await {
        tracing::error!(task = name, %message, "host work panicked");
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn work_that_panics_ends_logged_without_unwinding_further() {
        // the join would be a panic error if the panic had escaped `logged`
        let joined = tokio::spawn(super::logged("probe", async { panic!("the task broke") })).await;
        assert!(joined.is_ok(), "{joined:?}");
    }
}
