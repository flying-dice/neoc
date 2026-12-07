//! What a run does when it is asked to stop (Ctrl-C, SIGTERM).

use std::future::Future;

use neoc_vm::modules::std::workers::workers::ShutdownSignal;

/// The exit status of a run a signal ended, as a shell reports a process the signal killed: 128 and the signal's
/// number (130 for SIGINT, Ctrl-C; 143 for SIGTERM).
const INTERRUPTED: i32 = 130;
#[cfg(unix)]
const TERMINATED: i32 = 143;

/// What a run does when it is asked to stop (Ctrl-C, SIGTERM), as Lute's ends on Ctrl-C: the first signal fires the
/// shutdown signal of `std:workers`; a script waiting on it (`on_shutdown():wait()`) is left to clean up and end, and
/// any other run ends there, with 130 (SIGINT) or 143 (SIGTERM). A second signal ends the run at once. The handlers are
/// in place when this returns, before the script runs.
///
/// The signals are received on a thread of their own, with a runtime of its own built on that thread, so they are
/// handled whatever the script does meanwhile: a script that never yields (`while true do end`) holds the thread that
/// resumes it, and a listener on the run's runtime might never get its turn. If the thread or its runtime cannot be
/// made, that is said once, as a warning, and the run goes on without the handlers (a signal then ends it as the
/// system does).
pub fn install_shutdown_handler() {
    let listening = listen(
        || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
        },
        |mut signals| async move {
            let first = signals.next().await;
            let shutdown = ShutdownSignal::current();
            let cleaning_up = shutdown.has_waiters();
            shutdown.fire();
            if !cleaning_up {
                neoc_vm::exit(first);
            }
            let second = signals.next().await;
            neoc_vm::exit(second);
        },
    );
    if let Err(error) = listening {
        tracing::warn!(error = %error, "could not listen for Ctrl-C and SIGTERM");
        // the CLI installs no console subscriber of its own: the warning reaches the person on stderr
        eprintln!("warning: could not listen for Ctrl-C and SIGTERM: {error}");
    }
}

/// Start a thread of its own that builds its runtime with `build`, takes the signals over in it and runs `handle` on
/// them there. Returns once the signals are taken over, so a signal that arrives before the script runs is not lost;
/// what could not be done (the thread, the runtime) otherwise.
fn listen<B, H, F>(build: B, handle: H) -> Result<(), String>
where
    B: FnOnce() -> std::io::Result<tokio::runtime::Runtime> + Send + 'static,
    H: FnOnce(Signals) -> F + Send + 'static,
    F: Future<Output = ()>,
{
    let (ready, listening) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);
    std::thread::Builder::new()
        .name("neoc-signals".to_owned())
        .spawn(move || {
            let runtime = match build() {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = ready.send(Err(error.to_string()));
                    return;
                }
            };
            let signals = {
                let _entered = runtime.enter();
                Signals::new()
            };
            let _ = ready.send(Ok(()));
            runtime.block_on(handle(signals));
        })
        .map_err(|error| error.to_string())?;
    listening
        .recv()
        .map_err(|_| "the signal thread ended before it listened".to_owned())?
}

/// The signals that ask a run to stop, each with the exit status it ends a run with.
struct Signals {
    #[cfg(unix)]
    interrupt: Option<tokio::signal::unix::Signal>,
    #[cfg(unix)]
    terminate: Option<tokio::signal::unix::Signal>,
}

impl Signals {
    /// Takes the signals over now, in the runtime entered (a signal that arrives before the handler first runs is
    /// not lost).
    fn new() -> Self {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            Self {
                interrupt: signal(SignalKind::interrupt()).ok(),
                terminate: signal(SignalKind::terminate()).ok(),
            }
        }
        #[cfg(not(unix))]
        {
            Self {}
        }
    }

    /// The exit status of the next signal.
    async fn next(&mut self) -> i32 {
        #[cfg(unix)]
        {
            async fn received(signal: Option<&mut tokio::signal::unix::Signal>) {
                match signal {
                    Some(signal) => {
                        signal.recv().await;
                    }
                    None => std::future::pending().await,
                }
            }
            tokio::select! {
                () = received(self.interrupt.as_mut()) => INTERRUPTED,
                () = received(self.terminate.as_mut()) => TERMINATED,
            }
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
            INTERRUPTED
        }
    }
}

#[cfg(test)]
mod tests {
    use super::listen;

    /// The runtime is built on the signal thread itself, and the handler runs there with the signals taken over.
    #[test]
    fn the_signal_thread_builds_its_runtime_on_itself() {
        let (built_on, built) = std::sync::mpsc::channel();
        let (handled_on, handled) = std::sync::mpsc::channel();
        let listening = listen(
            move || {
                let _ = built_on.send(std::thread::current().name().map(str::to_owned));
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
            },
            move |_signals| async move {
                let _ = handled_on.send(std::thread::current().name().map(str::to_owned));
            },
        );
        assert_eq!(listening, Ok(()));
        let thread = Some("neoc-signals".to_owned());
        assert_eq!(
            built.recv_timeout(std::time::Duration::from_secs(10)).ok(),
            Some(thread.clone())
        );
        assert_eq!(
            handled
                .recv_timeout(std::time::Duration::from_secs(10))
                .ok(),
            Some(thread)
        );
    }

    /// A runtime that cannot be built is handed back as an error to say, not a panic, and nothing is handled.
    #[test]
    fn a_runtime_that_cannot_be_built_is_reported_not_a_panic() {
        let (handled_on, handled) = std::sync::mpsc::channel::<()>();
        let listening = listen(
            || Err(std::io::Error::other("no runtime here")),
            move |_signals| async move {
                let _ = handled_on.send(());
            },
        );
        assert_eq!(listening, Err("no runtime here".to_owned()));
        assert!(
            handled
                .recv_timeout(std::time::Duration::from_millis(100))
                .is_err()
        );
    }
}
