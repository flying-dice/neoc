//! What runs a script once the command line is out of the way: the engine, the runtime it is driven on, the
//! shutdown signal, and the executable that carries its script (`neoc compile`, `lib:compile`).

use std::env;
use std::sync::{Arc, OnceLock};
use tracing::Instrument as _;

use neoc_native::DynamicLoader;
use neoc_vm::PackageConfig;
use neoc_vm::modules::lib::compile::{Embedded, TrailerError, detect_embedded_from};
use neoc_vm::modules::std::workers::workers::ShutdownSignal;
use neoc_vm::resolve::{FsSource, ModuleSource};

use neoc_package::bundle;

use crate::errors::{self, NeocError};
use crate::native;
use crate::permissions::{Context, Permissions};

/// The chunk name of a compiled script that is not a bundle: the executable carries no file name for it.
const COMPILED_CHUNK: &str = "<compiled>";

pub fn report_error(err: NeocError) -> ! {
    eprintln!("{:?}", miette::Report::new(err));
    neoc_vm::exit(1);
}

/// Ends the run with status 1, after writing `report` to stderr (nothing when it is empty: the run said it already).
pub fn fail(report: &str) -> ! {
    // coverage: the process ends here, so no unit test runs this function; unit tests check every report it is given
    // (`script_report`, `run`, `run_command`) and the features check the exit
    if !report.is_empty() {
        eprintln!("{report}");
    }
    neoc_vm::exit(1);
}

/// What stderr gets for a runtime fault from a script. A refused or missing module gets its own diagnostic (the call
/// site and the fixes); anything else is written as Lute writes it: the message, `stacktrace:` and the script's frames
/// (`neoc_vm::report::lute_report`). `files` reads the text of another file of the script (one the `require` that
/// failed is in), by the name its chunk has.
fn script_report(
    e: &mlua::Error,
    source: &str,
    name: &str,
    files: &dyn Fn(&str) -> Option<String>,
) -> String {
    match errors::extract_permission_error(e, source, name, files)
        .or_else(|| errors::extract_require_error(e, source, name, files))
    {
        Some(diagnostic) => format!("{:?}", miette::Report::new(diagnostic)),
        None => neoc_vm::report::lute_report(e),
    }
}

/// Runs one chunk of a script, the file `name` (or `<eval>`, `<compiled>`): the one way every entry (a file, `--eval`,
/// a package, a compiled executable) runs script code, so each gets the same diagnostics. The chunk is named
/// `@<name>`, as Lute names a script, so an error reads `<name>:<line>:`. `Err` is what stderr gets for the fault
/// ([`script_report`]).
pub async fn try_run_script(
    engine: &mlua::Lua,
    source: &[u8],
    name: &str,
    files: &(dyn Fn(&str) -> Option<String> + Sync),
) -> Result<(), String> {
    let chunk = neoc_vm::load_source(engine, source).set_name(format!("@{name}"));
    execute(engine, chunk)
        .await
        .map_err(|e| script_report(&e, &String::from_utf8_lossy(source), name, files))
}

/// [`try_run_script`], ending the run through [`fail`] when the script fails.
pub async fn run_script(
    engine: &mlua::Lua,
    source: &[u8],
    name: &str,
    files: &(dyn Fn(&str) -> Option<String> + Sync),
) {
    if let Err(report) = try_run_script(engine, source, name, files).await {
        // coverage: ends the process (`fail`); the features check it
        fail(&report);
    }
}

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
/// The signals are received on a thread of their own, with a runtime of its own, so they are handled whatever the
/// script does meanwhile: a script that never yields (`while true do end`) holds the thread that resumes it, and a
/// listener on the run's runtime might never get its turn.
pub fn install_shutdown_handler() {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("error: could not listen for Ctrl-C and SIGTERM: {error}");
            return;
        }
    };
    // taken over now, in the listener's runtime, so a signal that arrives before its thread first runs is not lost
    let mut signals = {
        let _entered = runtime.enter();
        Signals::new()
    };
    let started = std::thread::Builder::new()
        .name("neoc-signals".to_owned())
        .spawn(move || {
            runtime.block_on(async move {
                let first = signals.next().await;
                let shutdown = ShutdownSignal::current();
                let cleaning_up = shutdown.has_waiters();
                shutdown.fire();
                if !cleaning_up {
                    neoc_vm::exit(first);
                }
                let second = signals.next().await;
                neoc_vm::exit(second);
            });
        });
    if let Err(error) = started {
        eprintln!("error: could not listen for Ctrl-C and SIGTERM: {error}");
    }
}

/// The signals that ask a run to stop, each with the exit status it ends a run with.
struct Signals {
    #[cfg(unix)]
    interrupt: Option<tokio::signal::unix::Signal>,
    #[cfg(unix)]
    terminate: Option<tokio::signal::unix::Signal>,
}

impl Signals {
    /// Takes the signals over now (a signal that arrives before the handler first runs is not lost).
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

/// What `package` and `require` are made of for a script run here: Luau files read from `source` (`./` is its root),
/// native libraries opened by `neoc-native`, and every module asked about through `policy`. Where `require` looks is
/// `package.path` and `package.cpath`, which start from `LUA_PATH` and `LUA_CPATH`.
pub fn package_config(
    source: Arc<dyn ModuleSource>,
    policy: Option<Arc<Permissions>>,
) -> PackageConfig {
    let config = PackageConfig::default()
        .reading(source)
        .loading_native(Arc::new(DynamicLoader::new()));
    match policy {
        Some(policy) => config.policed(policy),
        None => config,
    }
}

/// [`package_config`] over the file system, `./` being the working directory: what a script run from a path gets.
pub fn fs_package_config(policy: Option<Arc<Permissions>>) -> PackageConfig {
    package_config(Arc::new(FsSource), policy)
}

/// Builds the Lua engine (unsafe globals stripped, `package` and `require` as `config` says),
/// binding `user_args` as the `_NEOC_ARGS` global when any were supplied. `program` is what is being run, as it was
/// given (a script's path, a package's, `<eval>`, a compiled executable's own name), which `@lute/process.args` puts
/// before the arguments as Lute does, both recorded as they are now. Exits the process on engine-init failure.
pub fn engine_with_args(program: &str, user_args: &[String], config: &PackageConfig) -> mlua::Lua {
    let made = tracing::info_span!(target: "neoc_perf", "vm.engine")
        .in_scope(|| neoc_vm::package::make_engine(neoc_vm::Life::new(), config));
    let engine = made.unwrap_or_else(|e| {
        report_error(NeocError::EngineInit(e.to_string()));
    });
    // the whole invocation, kept before the script runs: `process.args` is not what the script made of `_NEOC_ARGS`
    neoc_vm::lute::set_invocation(&engine, program, user_args);
    if !user_args.is_empty() {
        let bound = engine.create_table().and_then(|tbl| {
            for (i, arg) in user_args.iter().enumerate() {
                tbl.set(i + 1, arg.as_str())?;
            }
            engine.globals().set("_NEOC_ARGS", tbl)
        });
        if let Err(e) = bound {
            report_error(NeocError::EngineInit(e.to_string()));
        }
    }
    engine
}

/// Run one named Luau chunk on the engine's scheduler, as Lute runs a script: the chunk is the first thread, resumed
/// with what was run and its arguments as its `...` (the invocation `engine_with_args` recorded), and the run lasts
/// until no work is left (no thread ready or waiting, no live handle). Times its active and suspended polls.
async fn execute(engine: &mlua::Lua, chunk: mlua::chunk::Chunk<'_>) -> mlua::Result<()> {
    use mlua::IntoLuaMulti as _;
    let main = chunk.into_function()?;
    let invocation = mlua::Variadic::from(neoc_vm::lute::invocation(engine).unwrap_or_default());
    let args = invocation.into_lua_multi(engine)?;
    neoc_vm::scheduler::Scheduler::run_with(engine, main, args)
        .instrument(tracing::info_span!(target: "neoc_perf", "vm.execute"))
        .await
}

/// After a run: reports the `std:task` tasks that failed and that nothing awaited, and exits with code 1 if any did,
/// or if a thread of `@lute/task` failed (each was reported when it did).
pub async fn drain_scheduler(engine: &mlua::Lua) {
    if let Some(scheduler) = engine.app_data_ref::<neoc_vm::scheduler::Scheduler>() {
        scheduler.wait_all();
        if scheduler.had_task_errors() {
            neoc_vm::exit(1);
        }
    }
}

/// Check for an embedded payload in the current executable. If found, run it
/// directly and skip the normal filesystem-based entry path.
fn detect_embedded_payload() -> Option<Embedded> {
    let exe = std::env::current_exe().ok()?;
    match detect_embedded_from(&exe) {
        Ok(payload) => payload,
        Err(TrailerError::UnknownVersion(version)) => {
            report_error(NeocError::CorruptPayload {
                detail: format!(
                    "compiled with a newer version of neoc (trailer version {version:#04x}); \
                     please upgrade your neoc installation"
                ),
            });
        }
        Err(TrailerError::CorruptHeader) => {
            report_error(NeocError::CorruptPayload {
                detail: "embedded module list is corrupt".to_string(),
            });
        }
        Err(TrailerError::CorruptBounds { .. }) => {
            report_error(NeocError::CorruptPayload {
                detail: "embedded payload descriptor is corrupt (offset or length out of range)"
                    .to_string(),
            });
        }
    }
}

/// Runs the in-memory payload bundled into a self-contained executable. It loads the modules it was built with and
/// never asks for more; an executable built before permissions existed carries no list and loads any module. The
/// native libraries it carries are extracted to the cache and put first on `package.cpath`. The bundled Luau is in
/// `package.preload`; any other file is found as for any script, so a script that is not a bundle (`lib:compile`'s)
/// finds the files it requires where it runs.
async fn run_embedded(embedded: &Embedded) {
    install_shutdown_handler();

    // Lute hands a bundled executable its whole command line, its own name first (`argv[0]`)
    let mut user_args: Vec<String> = env::args().collect();
    let program = if user_args.is_empty() {
        String::new()
    } else {
        user_args.remove(0)
    };

    let policy = embedded.allow.as_ref().map(|allow| {
        let dir = env::current_dir().unwrap_or_default();
        Arc::new(Permissions::new(
            allow.iter().cloned(),
            false,
            Context::Compiled,
            dir,
        ))
    });
    let libraries = embedded
        .natives
        .iter()
        .map(|native| (native.file.as_str(), native.bytes.as_slice()));
    let cpath = native::extract(libraries).unwrap_or_else(|e| report_error(NeocError::Runtime(e)));
    let config = PackageConfig {
        cpath_first: cpath,
        ..fs_package_config(policy)
    };
    let engine = engine_with_args(&program, &user_args, &config);

    run_chunks(&engine, embedded.source.as_slice()).await;

    drain_scheduler(&engine).await;
}

/// Runs a bundle one file at a time, each chunk named for its file as under `neoc run`, so an error names the script and
/// its line. A script that is not a bundle runs whole.
async fn run_chunks(engine: &mlua::Lua, source: &[u8]) {
    let text = String::from_utf8_lossy(source);
    let chunks = bundle::chunks(&text);
    let other = |file: &str| {
        chunks
            .iter()
            .find(|chunk| chunk.file == file)
            .map(|chunk| chunk.text.to_owned())
    };
    if chunks.is_empty() {
        run_script(engine, source, COMPILED_CHUNK, &|_| None).await;
        return;
    }
    for chunk in &chunks {
        run_script(engine, chunk.text.as_bytes(), chunk.file, &other).await;
    }
}

/// Builds the multi-thread tokio runtime the Lua engine paths drive on, then
/// blocks on `fut`.
///
/// The workers have `VM_THREAD_STACK` of stack, and `fut` runs on a worker (not on the main thread, whose stack the
/// operating system decides), so every thread that polls the VM is known to have it.
pub fn block_on_runtime<F: std::future::Future<Output = ()> + Send + 'static>(
    mode: &'static str,
    fut: F,
) {
    let _ = block_on_runtime_outcome(mode, async move {
        fut.await;
        Ok(())
    });
}

/// The exit status a run's outcome ends the process with: 0 for success, 1 for the failure `neoc run` reports
/// ([`fail`]).
pub fn exit_code(outcome: &Result<(), String>) -> i32 {
    i32::from(outcome.is_err())
}

/// Starts the trace of a run, if `NEOC_TRACE_ENDPOINT` asks for one (a trace that cannot start is reported, and the run
/// goes on untraced). The first trace of a process installs its global tracing subscriber and a second one panics, so
/// a unit test that runs `neoc run` in this process more than once never traces, even when the environment sets
/// `NEOC_TRACE_ENDPOINT` (`unsafe_code` is denied, so a test cannot clear it). The traced runs are checked in a child
/// process of their own, one run each (`tests::traced_child`, which the parent test starts with `tests::TRACE_CHILD`
/// set, the switch that lets a test build trace), and end to end in `spec/neoc/test_024_trace_capture.py`.
fn start_trace(mode: &'static str) -> Option<neoc_diagnostics::CliRun> {
    #[cfg(test)]
    std::env::var_os(tests::TRACE_CHILD)?;
    match neoc_diagnostics::CliRun::start(mode) {
        Ok(run) => run,
        Err(error) => {
            eprintln!("error: could not start runtime tracing: {error}");
            None
        }
    }
}

/// [`block_on_runtime`] for a run that reports its failure instead of exiting: the outcome comes back to the caller,
/// and the trace of the run (`NEOC_TRACE_ENDPOINT`) ends with the status the process will exit with
/// ([`exit_code`]), not 0.
pub fn block_on_runtime_outcome<F>(mode: &'static str, fut: F) -> Result<(), String>
where
    F: std::future::Future<Output = Result<(), String>> + Send + 'static,
{
    static PROFILE: OnceLock<neoc_diagnostics::CliRun> = OnceLock::new();
    let profile = match start_trace(mode) {
        Some(run) => {
            let profile = PROFILE.get_or_init(|| run);
            neoc_vm::set_exit_hook(|code| {
                // always set: the hook is registered after the trace is
                PROFILE
                    .get()
                    .into_iter()
                    .for_each(|profile| profile.finish(code));
            });
            Some(profile)
        }
        None => None,
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(neoc_vm::VM_THREAD_STACK)
        .build()
        // coverage: an OS refusal to build the runtime (no threads), which no test can cause; it ends the process
        .unwrap_or_else(|e| report_error(NeocError::EngineInit(e.to_string())));
    let outcome = runtime.block_on(async move {
        let task = match profile {
            Some(run) => tokio::spawn(run.instrument(fut)),
            None => tokio::spawn(fut),
        };
        match task.await {
            Ok(outcome) => outcome,
            Err(e) => match e.try_into_panic() {
                Ok(panic) => std::panic::resume_unwind(panic),
                // coverage: a cancelled run task, which nothing can do (its handle is private); it ends the process
                Err(e) => report_error(NeocError::Runtime(e.to_string())),
            },
        }
    });
    // the run is over: a blocking job a script gave up on (a read of a pipe in a coroutine it closed) does not keep
    // the program alive, as dropping the runtime would, waiting for it
    runtime.shutdown_background();
    // an engine that outlives the run (a worker thread still has it) must not leave its processes behind
    neoc_vm::kill_processes();
    if let Some(run) = profile {
        run.finish(exit_code(&outcome));
    }
    outcome
}

/// Runs the script this executable carries, if it carries one. Returns whether there was a script: a plain `neoc` has
/// none and goes on to parse its command line, so a bundled executable never sees a CLI surface.
pub fn run_if_embedded() -> bool {
    let Some(embedded) = detect_embedded_payload() else {
        return false;
    };
    block_on_runtime("compiled", async move { run_embedded(&embedded).await });
    true
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};

    /// The variable that lets a test build trace (`start_trace` never traces without it) and tells [`traced_child`]
    /// what to run in its own process: `<mode>|<ok or err>`.
    pub(super) const TRACE_CHILD: &str = "NEOC_TEST_TRACE_CHILD";

    /// In a child, with the global tracing subscriber still free: a traced run of `<mode>` that succeeds or fails, as
    /// [`TRACE_CHILD`] says, whose outcome the run gives back unchanged, or that exits the process with 3 as a script's
    /// `process.exit(3)` does.
    #[test]
    #[ignore = "run in a child process by the traced_* tests"]
    fn traced_child() {
        let Ok(what) = std::env::var(TRACE_CHILD) else {
            return;
        };
        let (mode, ends) = what.split_once('|').unwrap_or_default();
        let mode = if mode == "eval" { "eval" } else { "file" };
        if ends == "exit" {
            // a script's `process.exit`: the run never gets back, and the exit hook ends the trace
            let _ = super::block_on_runtime_outcome(mode, async { neoc_vm::exit(3) });
        }
        let outcome = if ends == "ok" {
            Ok(())
        } else {
            Err("boom".to_owned())
        };
        assert_eq!(
            super::block_on_runtime_outcome(mode, std::future::ready(outcome.clone())),
            outcome
        );
    }

    /// Serves OTLP/HTTP on a loopback port of its own, answering every export with an empty success: the endpoint to
    /// give a run, and the bodies the exports carry as they arrive.
    fn collector() -> (String, std::sync::mpsc::Receiver<Vec<u8>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/v1/traces", listener.local_addr().unwrap());
        let (sent, bodies) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = Vec::new();
                let mut chunk = [0u8; 4096];
                let body = loop {
                    let read = stream.read(&mut chunk).unwrap();
                    request.extend_from_slice(&chunk[..read]);
                    let Some(end) = request.windows(4).position(|w| w == b"\r\n\r\n") else {
                        assert!(read > 0, "the request ended inside its head");
                        continue;
                    };
                    let head = String::from_utf8_lossy(&request[..end]).to_ascii_lowercase();
                    let length: usize = head
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length:"))
                        .map(|value| value.trim().parse().unwrap())
                        .unwrap();
                    if request.len() >= end + 4 + length {
                        break request[end + 4..end + 4 + length].to_vec();
                    }
                    assert!(read > 0, "the request ended inside its body");
                };
                // Publish the body before acknowledging it: the child ends once it has the 200, and the parent
                // must find the body waiting.
                let _ = sent.send(body);
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
                    .unwrap();
            }
        });
        (endpoint, bodies)
    }

    /// Runs [`traced_child`] alone, in a child process of this test binary, with the trace going to `endpoint`: how it
    /// ended, and what it wrote to stderr. The child gets none of the caller's OpenTelemetry settings
    /// (`OTEL_TRACES_SAMPLER=always_off` or `OTEL_SDK_DISABLED=true` would drop the root span the test looks for).
    fn in_a_child(what: &str, endpoint: &str) -> (std::process::ExitStatus, String) {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("OTEL_") {
                command.env_remove(name);
            }
        }
        let out = command
            .args([
                "--exact",
                "host::tests::traced_child",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(TRACE_CHILD, what)
            .env("NEOC_TRACE_ENDPOINT", endpoint)
            .output()
            .unwrap();
        (
            out.status,
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    /// The length of `text` as OTLP writes it, in one byte.
    fn len(text: &str) -> u8 {
        u8::try_from(text.len()).unwrap()
    }

    /// A string attribute as OTLP encodes it (a key-value pair holding a string): `key` and `value`, length first.
    fn string_attribute(key: &str, value: &str) -> Vec<u8> {
        let mut bytes = vec![0x0a, len(key)];
        bytes.extend_from_slice(key.as_bytes());
        bytes.extend_from_slice(&[0x12, len(value) + 2, 0x0a, len(value)]);
        bytes.extend_from_slice(value.as_bytes());
        bytes
    }

    /// An integer attribute as OTLP encodes it, for a value under 128.
    fn int_attribute(key: &str, value: u8) -> Vec<u8> {
        let mut bytes = vec![0x0a, len(key)];
        bytes.extend_from_slice(key.as_bytes());
        bytes.extend_from_slice(&[0x12, 2, 0x18, value]);
        bytes
    }

    /// A traced run exports one root span, `cli.run`, carrying the mode it ran in and the status the process exits
    /// with: 0 for a run that succeeded, 1, and an error status, for one that failed, and the code of a script that
    /// exits (the exit hook). The export has gone out by the
    /// time the process ends, which flushes the provider.
    #[test]
    fn a_traced_run_exports_its_mode_and_exit_code() {
        for (mode, ends, code) in [
            ("file", "ok", 0),
            ("eval", "err", 1),
            ("eval", "ok", 0),
            ("file", "err", 1),
            ("file", "exit", 3),
        ] {
            let (endpoint, bodies) = collector();
            let (status, stderr) = in_a_child(&format!("{mode}|{ends}"), &endpoint);
            // the child ends the process itself with the status the trace says, or its test passes (0)
            assert_eq!(
                status.code(),
                Some(if ends == "exit" { i32::from(code) } else { 0 }),
                "{mode} {ends}: {status:?} {stderr}"
            );
            // the collector publishes a body before it acknowledges it, so it is waiting by now; the wait only
            // bounds a run that exported nothing
            let mut exported = bodies
                .recv_timeout(std::time::Duration::from_secs(10))
                .unwrap_or_default();
            exported.extend(bodies.try_iter().flatten());
            assert!(
                contains(&exported, b"cli.run"),
                "{mode} {ends}: no root span in {exported:?}"
            );
            assert!(
                contains(&exported, &string_attribute("mode", mode)),
                "{mode} {ends}: no mode in {exported:?}"
            );
            assert!(
                contains(&exported, &int_attribute("process.exit.code", code)),
                "{mode} {ends}: no exit code {code} in {exported:?}"
            );
            assert_eq!(
                contains(&exported, b"nonzero exit"),
                code != 0,
                "{mode} {ends}: the error status is for a failed run only"
            );
        }
    }

    /// A trace that cannot start (an endpoint that is no URL) is reported on stderr, and the run goes on untraced and
    /// ends as it would have.
    #[test]
    fn a_trace_that_cannot_start_is_reported_and_the_run_goes_on() {
        let (status, stderr) = in_a_child("file|ok", "not a url");
        assert!(status.success(), "{status:?} {stderr}");
        assert!(
            stderr.contains(
                "error: could not start runtime tracing: build the runtime trace exporter"
            ),
            "{stderr}"
        );
    }

    /// A run's trace ends with the status the process exits with: 0 for a run that succeeded, 1 for one that failed
    /// (the root span said 0 for every run, a failed one included), and the outcome comes back to its caller.
    #[test]
    fn a_run_ends_its_trace_with_the_status_its_outcome_exits_with() {
        assert_eq!(super::exit_code(&Ok(())), 0);
        assert_eq!(super::exit_code(&Err("boom".to_owned())), 1);
        // an empty report is a failure too (a failed test said its verdict already)
        assert_eq!(super::exit_code(&Err(String::new())), 1);
        assert_eq!(
            super::block_on_runtime_outcome("file", async { Ok(()) }),
            Ok(())
        );
        assert_eq!(
            super::block_on_runtime_outcome("file", async { Err("boom".to_owned()) }),
            Err("boom".to_owned())
        );
    }

    /// A run whose script panics panics on the caller's thread, with the panic's own message: the task it ran on is
    /// not the end of it.
    #[test]
    fn a_panic_in_a_run_resumes_on_the_callers_thread() {
        let panicked = std::panic::catch_unwind(|| {
            let _ = super::block_on_runtime_outcome("file", async { panic!("script panic") });
        })
        .unwrap_err();
        assert_eq!(panicked.downcast_ref::<&str>(), Some(&"script panic"));
    }

    /// A script's main chunk is given what was run, as it was given, and the script's arguments, as Lute gives them.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_main_chunk_is_given_what_was_run_and_its_arguments() {
        let config = super::fs_package_config(None);
        let engine =
            super::engine_with_args("s.luau", &["a".to_owned(), "b c".to_owned()], &config);
        let chunk = engine
            .load("error(select('#', ...) .. ':' .. table.concat({ ... }, '|'), 0)")
            .set_name("@./s.luau");
        let said = super::execute(&engine, chunk)
            .await
            .err()
            .map(|error| error.to_string());
        assert!(
            said.as_deref()
                .is_some_and(|said| said.contains("3:s.luau|a|b c")),
            "{said:?}"
        );
    }

    /// The main chunk is the main thread's own function: no frame of neoc's sits below it, so `error(msg, 2)` from it
    /// raises the bare message and `debug.info(2, ...)` finds nothing, as in Lute.
    #[tokio::test(flavor = "multi_thread")]
    async fn no_frame_of_neocs_is_below_the_main_chunk() {
        let config = super::fs_package_config(None);
        let engine = super::engine_with_args("s.luau", &[], &config);
        let chunk = engine
            .load("error('below: ' .. tostring((debug.info(2, 'sl'))), 2)")
            .set_name("@./s.luau");
        let said = super::execute(&engine, chunk)
            .await
            .err()
            .map(|error| error.to_string());
        assert!(
            said.as_deref()
                .is_some_and(|said| said.starts_with("runtime error: below: nil\n")),
            "{said:?}"
        );
    }

    /// What stderr gets for a failed script: Lute's report, or neoc's diagnostic of a refused module, with its call
    /// site and fix.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_failed_script_is_reported_as_lute_reports_it_or_with_neocs_diagnostic() {
        let open = super::fs_package_config(None);
        let engine = super::engine_with_args("s.luau", &[], &open);
        let failed = super::try_run_script(
            &engine,
            b"local function f() error('boom') end\nf()",
            "./s.luau",
            &|_| None,
        )
        .await
        .unwrap_err();
        assert!(
            failed.starts_with("./s.luau:1: boom\nstacktrace:\n[C] function error\n"),
            "{failed}"
        );
        assert_eq!(
            super::try_run_script(&engine, b"return 1", "./s.luau", &|_| None).await,
            Ok(())
        );

        let dir = std::env::current_dir().unwrap();
        let refusing = super::Permissions::new(Vec::new(), false, super::Context::Run, dir);
        let config = super::fs_package_config(Some(std::sync::Arc::new(refusing)));
        let engine = super::engine_with_args("s.luau", &[], &config);
        let source = "local ok = pcall(require, '@lute/system')\nrequire('@lute/system')";
        let refused = super::try_run_script(&engine, source.as_bytes(), "./s.luau", &|_| None)
            .await
            .unwrap_err();
        assert!(refused.contains("neoc::E0004"), "{refused}");
        assert!(refused.contains("--allow @lute/system"), "{refused}");
    }
}
