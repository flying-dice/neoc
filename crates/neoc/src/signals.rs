//! What a run does when it is asked to stop (Ctrl-C, SIGTERM).

use std::future::Future;

use neoc_vm::modules::std::workers::workers::ShutdownSignal;

/// The exit status of a run a signal ended, as a shell reports a process the signal killed: 128 and the signal's
/// number (130 for SIGINT, Ctrl-C; 143 for SIGTERM).
const INTERRUPTED: i32 = 130;
#[cfg(unix)]
const TERMINATED: i32 = 143;

/// What a run does when it is asked to stop (Ctrl-C, SIGTERM), as Lute's ends on Ctrl-C: the first signal fires the
/// shutdown signal of `@neoc/workers`; a script waiting on it (`on_shutdown():wait()`) is left to clean up and end, and
/// any other run ends there, with 130 (SIGINT) or 143 (SIGTERM). A second signal ends the run at once. The handlers are
/// in place when this returns, before the script runs.
///
/// The signals are received on a thread of their own, with a runtime of its own built on that thread, so they are
/// handled whatever the script does meanwhile: a script that never yields (`while true do end`) holds the thread that
/// resumes it, and a listener on the run's runtime might never get its turn. If the thread or its runtime cannot be
/// made, that is said once, as a warning, and the run goes on without the handlers (a signal then ends it as the
/// system does).
pub fn install_shutdown_handler() {
    say_unlistened(listen(runtime, Signals::new, |signals| {
        on_signals(signals, ShutdownSignal::current(), |code| {
            neoc_vm::exit(code)
        })
    }));
}

/// The runtime of the signal thread.
fn runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
}

/// Say, once, that the signals could not be listened for; what was said, if anything.
fn say_unlistened(listening: Result<(), String>) -> Option<String> {
    let error = listening.err()?;
    tracing::warn!(error = %error, "could not listen for Ctrl-C and SIGTERM");
    // the CLI installs no console subscriber of its own: the warning reaches the person on stderr
    let line = format!("warning: could not listen for Ctrl-C and SIGTERM: {error}");
    eprintln!("{line}");
    Some(line)
}

/// What asks a run to stop: each request, as the exit status it ends a run with.
trait Stops {
    /// The exit status of the next request to stop.
    fn next(&mut self) -> impl Future<Output = i32>;
}

/// The handling of the requests to stop: the first fires `shutdown` and, unless something waits on it to clean up,
/// ends the run with `exit`; the second ends it whatever waits.
async fn on_signals(mut signals: impl Stops, shutdown: ShutdownSignal, exit: impl Fn(i32)) {
    let first = signals.next().await;
    let cleaning_up = shutdown.has_waiters();
    shutdown.fire();
    if !cleaning_up {
        exit(first);
        return;
    }
    exit(signals.next().await);
}

/// Start a thread of its own that builds its runtime with `build`, takes the signals over in it with `take` and runs
/// `handle` on them there. Returns once the signals are taken over, so a signal that arrives before the script runs is
/// not lost; what could not be done (the thread, the runtime) otherwise.
fn listen<B, T, S, H, F>(build: B, take: T, handle: H) -> Result<(), String>
where
    B: FnOnce() -> std::io::Result<tokio::runtime::Runtime> + Send + 'static,
    T: FnOnce() -> S + Send + 'static,
    H: FnOnce(S) -> F + Send + 'static,
    F: Future<Output = ()>,
{
    let (ready, listening) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);
    let spawned = std::thread::Builder::new()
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
                take()
            };
            let _ = ready.send(Ok(()));
            runtime.block_on(handle(signals));
        });
    // its error is the system refusing a thread, which no test can make it do
    spawned.map_err(|error| error.to_string())?;
    let said = listening.recv();
    said.map_err(|_| "the signal thread ended before it listened".to_owned())?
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
    /// not lost). A signal that cannot be taken over is never received.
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
}

impl Stops for Signals {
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
mod tests;
