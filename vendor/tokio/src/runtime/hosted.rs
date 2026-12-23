//! A `multi_thread` runtime with no threads of its own. A host runs its tasks on the host's threads, any of them at once,
//! and turns its driver when the driver's descriptor is readable or the next timer is due.
//!
//! Not in tokio as published. `event_loop`, which is, has one thread run every task.

use crate::runtime::scheduler::{self, multi_thread};
use crate::runtime::{context, task, Handle};
use crate::task::coop;

use std::time::Duration;

/// Whose threads run the tasks.
pub trait Host: Send + Sync + 'static {
    /// To be run, once, by any thread, and not by this call. `yields`: after what is ready already.
    fn ready(&self, task: Ready, yields: bool);
    /// Runs `f` now, on this thread, which may be kept for long.
    fn block(&self, f: &mut dyn FnMut());
}

/// A task that is ready to go on. Dropped, it does not.
pub struct Ready(pub(crate) task::Notified<std::sync::Arc<multi_thread::Handle>>);

impl std::fmt::Debug for Ready {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Ready")
    }
}

impl Ready {
    /// Goes on with the task, inside its runtime, which is `on`.
    pub fn run(self, on: &Handle) {
        let scheduler::Handle::MultiThread(handle) = &on.inner else {
            unreachable!("only a hosted runtime makes one");
        };
        let run = || {
            context::enter_runtime(&on.inner, true, |_| {
                let task = handle.shared().owned.assert_owner(self.0);
                coop::budget(|| task.run());
            });
        };
        // the host's own runtime may be of this same copy of tokio
        if context::current_enter_context().is_entered() {
            context::exit_runtime(run);
        } else {
            run();
        }
    }
}

/// The driver of a hosted runtime.
pub struct Turns {
    handle: Handle,
    parker: multi_thread::Parker,
}

impl std::fmt::Debug for Turns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Turns")
    }
}

impl Turns {
    pub(crate) fn new(handle: Handle, parker: multi_thread::Parker) -> Self {
        Self { handle, parker }
    }

    /// The runtime.
    pub fn handle(&self) -> &Handle {
        &self.handle
    }

    /// Readable when there is something for [`Turns::turn`] to do, but for timers.
    #[cfg(unix)]
    pub fn event_fd(&self) -> Option<std::os::fd::RawFd> {
        self.handle.inner.driver().event_fd()
    }

    /// Tells the tasks what happened, without waiting. How long until it is to be called again whatever the descriptor
    /// says, if at all.
    pub fn turn(&mut self) -> Option<Duration> {
        let driver = self.handle.inner.driver();
        self.parker.park_timeout(driver, Duration::ZERO);
        if driver.has_io_backlog() {
            return Some(Duration::ZERO);
        }
        #[cfg(feature = "time")]
        return driver.time.as_ref()?.next_timeout(&driver.clock);
        #[cfg(not(feature = "time"))]
        None
    }
}

/// The runtime of the task that runs, if a host runs it.
pub(crate) fn current() -> Option<std::sync::Arc<multi_thread::Handle>> {
    match Handle::try_current().ok()?.inner {
        scheduler::Handle::MultiThread(handle) if handle.host.is_some() => Some(handle),
        _ => None,
    }
}

/// `block_in_place` in such a task.
pub(crate) fn block<R>(handle: &multi_thread::Handle, f: impl FnOnce() -> R) -> R {
    let budget = coop::stop();
    let (mut f, mut got) = (Some(f), None);
    context::exit_runtime(|| {
        handle.host.as_ref().expect("a host").block(&mut || {
            got = f.take().map(|f| f());
        });
    });
    coop::set(budget);
    got.expect("the host runs it")
}
