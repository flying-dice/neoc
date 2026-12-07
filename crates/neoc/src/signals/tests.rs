//! The signal thread and its handling, with the signals given by the test; the process-wide handlers are installed
//! only in a child process of the test ([`real_signals_end_the_run_as_a_shell_reports_them`]), never in the test's own.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use neoc_vm::modules::std::workers::workers::ShutdownSignal;

use super::{Signals, Stops, listen, on_signals, say_unlistened};

/// Requests to stop that the test sends.
struct Sent(tokio::sync::mpsc::UnboundedReceiver<i32>);

impl Stops for Sent {
    async fn next(&mut self) -> i32 {
        match self.0.recv().await {
            Some(code) => code,
            None => std::future::pending().await,
        }
    }
}

fn sent() -> (tokio::sync::mpsc::UnboundedSender<i32>, Sent) {
    let (send, received) = tokio::sync::mpsc::unbounded_channel();
    (send, Sent(received))
}

fn runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
}

/// The runtime is built on the signal thread itself, the signals are taken over in it before `listen` returns, and
/// the handler runs there: nothing of it runs on the caller's thread, and no handler of the process is installed.
#[test]
fn the_signal_thread_builds_its_runtime_and_takes_the_signals_over_on_itself() {
    let (built_on, built) = std::sync::mpsc::channel();
    let (taken_on, taken) = std::sync::mpsc::channel();
    let (handled_on, handled) = std::sync::mpsc::channel();
    let listening = listen(
        move || {
            let _ = built_on.send(std::thread::current().name().map(str::to_owned));
            runtime()
        },
        move || {
            let _ = taken_on.send(std::thread::current().name().map(str::to_owned));
            // a runtime is entered here: what takes the signals over needs one
            tokio::runtime::Handle::current();
        },
        move |()| async move {
            let _ = handled_on.send(std::thread::current().name().map(str::to_owned));
        },
    );
    assert_eq!(listening, Ok(()));
    let thread = Some("neoc-signals".to_owned());
    // `listen` returned after the signals were taken over
    assert_eq!(taken.try_recv().ok(), Some(thread.clone()));
    assert_eq!(built.try_recv().ok(), Some(thread.clone()));
    assert_eq!(
        handled.recv_timeout(Duration::from_secs(10)).ok(),
        Some(thread)
    );
}

/// A runtime that cannot be built is handed back as an error to say, not a panic, and nothing is handled.
#[test]
fn a_runtime_that_cannot_be_built_is_reported_not_a_panic() {
    let (handled_on, handled) = std::sync::mpsc::channel::<()>();
    let listening = listen(
        || Err(std::io::Error::other("no runtime here")),
        || (),
        move |()| async move {
            let _ = handled_on.send(());
        },
    );
    assert_eq!(listening, Err("no runtime here".to_owned()));
    assert!(handled.recv_timeout(Duration::from_millis(100)).is_err());
}

/// A signal thread that ends before it has taken the signals over is reported, not waited for.
#[test]
fn a_signal_thread_that_ends_before_it_listens_is_reported() {
    fn failing() {
        panic!("taking the signals over failed");
    }
    let listening = listen(runtime, failing, |()| async {});
    assert_eq!(
        listening,
        Err("the signal thread ended before it listened".to_owned())
    );
}

/// What could not be listened for is said once, as a warning; nothing is said when the signals are listened for.
#[test]
fn a_failure_to_listen_is_said_as_a_warning() {
    assert_eq!(say_unlistened(Ok(())), None);
    assert_eq!(
        say_unlistened(Err("no runtime here".to_owned())).as_deref(),
        Some("warning: could not listen for Ctrl-C and SIGTERM: no runtime here")
    );
}

/// The first request to stop fires the shutdown signal and, with nothing waiting on it, ends the run with its status.
#[tokio::test]
async fn the_first_signal_ends_a_run_that_does_not_clean_up() {
    let (send, signals) = sent();
    let shutdown = ShutdownSignal::default();
    let exits = Arc::new(Mutex::new(Vec::new()));
    let exited = exits.clone();
    send.send(130).unwrap();
    on_signals(signals, shutdown.clone(), move |code| {
        exited.lock().unwrap().push(code);
    })
    .await;
    assert!(shutdown.is_fired());
    assert_eq!(*exits.lock().unwrap(), [130]);
}

/// A run that waits on the shutdown signal is left to clean up after the first request; the second ends it at once.
#[tokio::test]
async fn a_run_that_cleans_up_is_ended_by_the_second_signal() {
    let (send, signals) = sent();
    let shutdown = ShutdownSignal::default();
    let waiter = shutdown.clone();
    let waiting = tokio::spawn(async move { waiter.wait().await });
    while !shutdown.has_waiters() {
        tokio::task::yield_now().await;
    }
    let exits = Arc::new(Mutex::new(Vec::new()));
    let exited = exits.clone();
    let handling = tokio::spawn(on_signals(signals, shutdown.clone(), move |code| {
        exited.lock().unwrap().push(code);
    }));
    send.send(143).unwrap();
    tokio::time::timeout(Duration::from_secs(10), waiting)
        .await
        .expect("the waiter went on")
        .unwrap();
    assert!(shutdown.is_fired());
    assert!(
        exits.lock().unwrap().is_empty(),
        "the run was ended while it cleaned up"
    );
    send.send(130).unwrap();
    tokio::time::timeout(Duration::from_secs(10), handling)
        .await
        .expect("handled")
        .unwrap();
    assert_eq!(*exits.lock().unwrap(), [130]);
}

/// A signal that could not be taken over is never received.
#[cfg(unix)]
#[tokio::test]
async fn a_signal_not_taken_over_is_never_received() {
    let mut signals = Signals {
        interrupt: None,
        terminate: None,
    };
    assert!(
        tokio::time::timeout(Duration::from_millis(50), signals.next())
            .await
            .is_err()
    );
}

/// Which scenario a child process of [`real_signals_end_the_run_as_a_shell_reports_them`] runs.
const CHILD: &str = "NEOC_SIGNALS_TEST_CHILD";

/// The real handlers, in a child process: the test runs itself again with only
/// [`child_installs_the_real_handlers`], sends it SIGINT or SIGTERM, and reads how it ended. With nothing waiting on
/// the shutdown signal, the first signal ends it: 130 for SIGINT, 143 for SIGTERM. With something waiting, the first
/// fires the signal and the second ends it.
#[cfg(unix)]
#[test]
fn real_signals_end_the_run_as_a_shell_reports_them() {
    use std::io::BufRead as _;

    for (scenario, signals, status) in [
        ("plain", &["INT"][..], 130),
        ("plain", &["TERM"][..], 143),
        ("cleaning", &["TERM", "INT"][..], 130),
    ] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "signals::tests::child_installs_the_real_handlers",
                "--ignored",
                "--nocapture",
            ])
            .args(["--test-threads", "1"])
            .env(CHILD, scenario)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
        // the test harness writes the test's name on the line before the child's own words
        let mut expect = |want: &str| {
            let found = lines
                .by_ref()
                .map_while(Result::ok)
                .any(|line| line.ends_with(want));
            assert!(found, "{scenario}: the child never said {want:?}");
        };
        expect("ready");
        for (n, signal) in signals.iter().enumerate() {
            if n > 0 {
                expect("fired");
            }
            let pid = child.id().to_string();
            let sent = std::process::Command::new("kill")
                .args([&format!("-{signal}"), &pid])
                .status()
                .unwrap();
            assert!(sent.success(), "{scenario}: kill -{signal} failed");
        }
        assert_eq!(
            child.wait().unwrap().code(),
            Some(status),
            "{scenario} {signals:?}"
        );
    }
}

/// The child process of [`real_signals_end_the_run_as_a_shell_reports_them`]: installs the real handlers (after
/// starting a wait on the shutdown signal, for `cleaning`), says `ready`, and waits to be ended by a signal.
#[cfg(unix)]
#[test]
#[ignore = "run in a child process by real_signals_end_the_run_as_a_shell_reports_them"]
fn child_installs_the_real_handlers() {
    use std::io::Write as _;

    let scenario =
        std::env::var(CHILD).expect("run by real_signals_end_the_run_as_a_shell_reports_them");
    if scenario == "cleaning" {
        std::thread::spawn(|| {
            runtime()
                .unwrap()
                .block_on(ShutdownSignal::current().wait());
            println!("fired");
            std::io::stdout().flush().unwrap();
        });
        while !ShutdownSignal::current().has_waiters() {
            std::thread::yield_now();
        }
    }
    super::install_shutdown_handler();
    println!("ready");
    std::io::stdout().flush().unwrap();
    std::thread::sleep(Duration::from_secs(20));
    panic!("no signal ended the child");
}
