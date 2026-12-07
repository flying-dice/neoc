//! `run` and `system`, as Lute's `run`, `system`, `parseOptions` and `executionHelper` build them: start a program,
//! wait for it to end, and give back how it ended and what it wrote.
//!
//! As Lute's `uv_spawn` with the `"default"` streams: the process's input is a pipe nothing is written to, held open
//! until it ends; its output and errors are pipes read as they fill, and the result holds what was read, with each
//! `\r\n` made `\n`. Lute stops reading when the process ends; here the readers are given until the pipes close, or
//! [`DRAIN`] after the end when something the process started keeps them open, so nothing the process wrote before
//! it ended is lost to the race between its end and the last read. At [`DRAIN`] the readers stop and close their
//! pipes, so a helper the process left running keeps no thread or buffer of this program alive: on Unix within
//! `POLL` (50 ms); elsewhere at the helper's next write, or when it closes the pipe.
//!
//! **Waiting.** As in Lute, the calling thread yields while the process runs
//! ([`async_function`](neoc_vm_core::lute::async_function)): the wait runs on tokio's blocking pool and the scheduler's
//! other threads run meanwhile. What can be refused before the process starts (arguments, options, a failed spawn) is
//! raised in the call, after the calling line. A call that is abandoned (a worker terminated, an engine shut down)
//! kills its process.
//!
//! **Lifetime.** A process belongs to the script that started it, as `std:process`'s do: it is killed when the call
//! waiting for it is abandoned, when the engine shuts down, and when neoc exits ([`neoc_vm_std::exit`] kills what
//! [`neoc_vm_std::process::track`] was given). Only the process itself: Lute starts it in neoc's own process group,
//! so a Ctrl-C at the terminal reaches it as it reaches neoc.

use std::collections::BTreeMap;
use std::future::Future;
use std::io;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use neoc_vm_core::lifecycle::Life;
use neoc_vm_core::lute::{LuteError, LuteResult};
use neoc_vm_core::mlua::{Lua, MultiValue, Table, Value};

use crate::env;
use crate::uv::{c_str, check_arg, check_string, os_string, strerror};

/// How long the readers of a process's output are given after it ended, when something it started still holds its
/// pipes open.
const DRAIN: Duration = Duration::from_millis(500);

/// How often a reader that is waiting for output looks whether it has been told to stop (Unix).
#[cfg(unix)]
const POLL: Duration = Duration::from_millis(50);

/// How much one read of an output pipe takes at most (libuv's suggested size).
const READ_CHUNK: usize = 64 * 1024;

/// `ProcessOptions`: what `parseOptions` reads from the options table.
#[derive(Default)]
struct Options {
    cwd: Option<Vec<u8>>,
    stdio: Option<Vec<u8>>,
    env: BTreeMap<Vec<u8>, Vec<u8>>,
    shell: Option<Vec<u8>>,
}

/// Located, as `luaL_error` raises it.
fn located<T>(message: impl Into<String>) -> LuteResult<T> {
    Err(LuteError::Located(message.into()))
}

/// `parseOptions(L, 2)`: the options table's `system`, `cwd`, `stdio` and `env`, read in that order (through
/// metamethods, as `lua_getfield` reads), each string checked at `-1` and each `env` pair at `-2` and `-1`.
fn options(lua: &Lua, value: Option<Value>, function: &str) -> LuteResult<Options> {
    let table = match value {
        None | Some(Value::Nil) => return Ok(Options::default()),
        Some(Value::Table(table)) => table,
        Some(_) => return located("process options must be a table"),
    };
    let string = |field: &str| -> LuteResult<Option<Vec<u8>>> {
        match table.get::<Value>(field)? {
            Value::Nil => Ok(None),
            value => Ok(Some(c_str(check_string(lua, value, -1, function)?))),
        }
    };
    let shell = string("system")?;
    let cwd = string("cwd")?;
    let stdio = string("stdio")?;
    let mut env = BTreeMap::new();
    match table.get::<Value>("env")? {
        Value::Nil => {}
        Value::Table(vars) => {
            for pair in vars.pairs::<Value, Value>() {
                let (name, value) = pair?;
                let name = c_str(check_string(lua, name, -2, function)?);
                let value = c_str(check_string(lua, value, -1, function)?);
                env.insert(name, value);
            }
        }
        _ => return located("process option 'env' must be a table"),
    }
    Ok(Options { cwd, stdio, env, shell })
}

/// `run(args, options?)`: runs `args[1]` with the rest of `args` as its arguments. The arguments are read and the
/// process started in the call, as Lute does before it yields; the future waits for it.
pub fn run(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<Table>> + use<>> {
    start_run(lua, args).map(|started| waited(lua, started))
}

/// `system(command, options?)`: runs `command` through the shell: `options.system`, else `$SHELL` (`%COMSPEC%` on
/// Windows), else `/bin/sh` (`cmd.exe`), with `-c` (`/c`).
pub fn system(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<Table>> + use<>> {
    start_system(lua, args).map(|started| waited(lua, started))
}

/// The wait for a process that was started, and Lute's result table once it ended.
fn waited(lua: &Lua, started: Started) -> impl Future<Output = LuteResult<Table>> + use<> {
    let lua = lua.clone();
    async move {
        let ended = started.ended().await?;
        result(&lua, &ended)
    }
}

/// What `run` reads from its arguments, and the process it starts.
fn start_run(lua: &Lua, args: MultiValue) -> LuteResult<Started> {
    let mut args = args.into_iter();
    let Some(Value::Table(list)) = args.next() else {
        return located("process.run expects a table of arguments as the first parameter");
    };
    let mut command = Vec::new();
    for i in 1..=list.raw_len() {
        command.push(c_str(check_string(lua, list.raw_get::<Value>(i)?, -1, "run")?));
    }
    let mut command = command.into_iter();
    let program = match command.next() {
        None => return located("process.run requires a non-empty table of arguments"),
        Some(program) if program.is_empty() => {
            return located("process.run requires a non-empty command as the first argument");
        }
        Some(program) => program,
    };
    let options = options(lua, args.next(), "run")?;
    start(lua, program, command.collect(), &options)
}

/// What `system` reads from its arguments, and the process it starts.
fn start_system(lua: &Lua, args: MultiValue) -> LuteResult<Started> {
    let args: Vec<Value> = args.into_iter().collect();
    let command = c_str(check_arg(lua, &args, 1, "system")?);
    if command.is_empty() {
        return located("process.system requires a non-empty string as the command");
    }
    let options = options(lua, args.get(1).cloned(), "system")?;
    #[cfg(windows)]
    let (variable, fallback, flag) = ("COMSPEC", "cmd.exe", "/c");
    #[cfg(not(windows))]
    let (variable, fallback, flag) = ("SHELL", "/bin/sh", "-c");
    let shell = shell(options.shell.as_deref(), env::get(variable.as_bytes()), fallback);
    start(lua, shell, vec![flag.into(), command], &options)
}

/// The shell `system` runs: the options' `system` when it is not empty, else the variable's value (`SHELL`,
/// `COMSPEC`) as `uv_os_getenv` reads it into Lute's 1024-byte buffer, where a longer value does not fit and counts as
/// none, else the fallback.
fn shell(named: Option<&[u8]>, variable: Option<Vec<u8>>, fallback: &str) -> Vec<u8> {
    match named {
        Some(named) if !named.is_empty() => named.to_vec(),
        _ => variable.filter(|value| value.len() < 1024).unwrap_or_else(|| fallback.into()),
    }
}

/// `executionHelper`, up to the wait: starts `program` with `args` as `options` say and registers it with the engine
/// and with neoc's exit (see the module docs).
fn start(lua: &Lua, program: Vec<u8>, args: Vec<Vec<u8>>, options: &Options) -> LuteResult<Started> {
    let mut command = Command::new(os_string(program));
    command.args(args.into_iter().map(os_string));
    env::apply(&mut command);
    for (name, value) in &options.env {
        command.env(os_string(name.clone()), os_string(value.clone()));
    }
    if let Some(cwd) = options.cwd.as_ref().filter(|cwd| !cwd.is_empty()) {
        command.current_dir(os_string(cwd.clone()));
    }
    let captured = match options.stdio.as_deref() {
        None | Some(b"" | b"default") => {
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            true
        }
        Some(b"inherit") => {
            command.stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit());
            false
        }
        Some(b"none") => {
            command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            false
        }
        Some(kind) => return located(format!("Invalid stdio kind: {}", String::from_utf8_lossy(kind))),
    };
    #[cfg(unix)]
    keep_children_for_the_wait();
    let child =
        command.spawn().or_else(|error| located(format!("Failed to spawn process: {}", strerror(&error))))?;
    let started = Started::new(child, captured);
    neoc_vm_std::process::track(&started.live);
    Life::of(lua).on_shutdown_with(&started.live, |live| live.kill());
    Ok(started)
}

/// As libuv's `uv_spawn` does before it starts a child on Linux (`uv_signal_start(&loop->child_watcher, uv__chld,
/// SIGCHLD)`): `SIGCHLD` gets a handler, once. With `SIGCHLD` ignored, a disposition neoc inherits from whoever started
/// it, Linux reaps each child the moment it ends and the wait finds nothing to reap (`ECHILD`); with a handler the
/// system keeps the child for the wait, as it does for Lute. The handler does nothing, and a program neoc starts begins
/// with the default disposition (`exec` resets a handled signal), as libuv's children do. A handler that cannot be
/// installed is no error, as in libuv: the wait then says what it finds.
#[cfg(unix)]
fn keep_children_for_the_wait() {
    static HANDLED: std::sync::Once = std::sync::Once::new();
    HANDLED.call_once(|| {
        let _ = signal_hook::flag::register(signal_hook::consts::SIGCHLD, Arc::new(AtomicBool::new(false)));
    });
}

/// How a process ended and what it wrote.
struct Ended {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The operating system's process, shared by the wait and whoever kills it.
///
/// A kill must never reach a process that was reaped: its id is then the system's to give to another. So the reap
/// and every kill take the same lock, and the standard library's `Child` remembers that it reaped the process: a kill
/// after that does nothing. On Unix the wait blocks without reaping (`waitid` with `WNOWAIT`) and reaps under the
/// lock once the process has ended; elsewhere the process's handle keeps its id from being given away, and the wait
/// looks under the lock, more and more seldom, whether it has ended.
struct Live {
    child: Mutex<Child>,
}

impl Live {
    /// Kill the process if it still runs. One that has just ended is no error: the wait says how it ended.
    fn kill(&self) {
        let mut child = lock(&self.child);
        if matches!(child.try_wait(), Ok(None)) {
            let _ = child.kill();
        }
    }

    /// Wait for the process to end, and reap it.
    fn wait(&self) -> io::Result<ExitStatus> {
        #[cfg(unix)]
        {
            use rustix::process::{WaitId, WaitIdOptions, waitid};
            let options = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
            self.wait_until(|pid| waitid(WaitId::Pid(pid), options).map(drop))
        }
        #[cfg(not(unix))]
        {
            let mut pause = Duration::from_millis(1);
            loop {
                if let Some(status) = lock(&self.child).try_wait()? {
                    return Ok(status);
                }
                std::thread::sleep(pause);
                pause = (pause * 2).min(Duration::from_millis(20));
            }
        }
    }
}

/// The wait on Unix: blocks in `ended` (the system's `waitid` without reaping) outside the lock until the process
/// ended, then reaps it under the lock.
#[cfg(unix)]
impl Live {
    fn wait_until(
        &self,
        mut ended: impl FnMut(rustix::process::Pid) -> rustix::io::Result<()>,
    ) -> io::Result<ExitStatus> {
        use rustix::io::Errno;
        let pid = rustix::process::Pid::from_child(&lock(&self.child));
        loop {
            match ended(pid) {
                // ended, or reaped already by a kill that found it ended: the reap says how
                Ok(()) | Err(Errno::CHILD) => break,
                // coverage-unit-only: a signal handler ran and the call was not restarted; the handlers neoc installs
                // ask for the restart (`SA_RESTART`)
                Err(Errno::INTR) => {}
                // coverage-unit-only: the system refused the call (a sandbox's policy); said before the lock is taken,
                // so a kill never waits behind a reap that would block
                Err(error) => return Err(error.into()),
            }
        }
        lock(&self.child).wait()
    }
}

impl neoc_vm_std::process::Kill for Live {
    fn kill(&self) {
        Live::kill(self);
    }
}

/// Kills the process when the call waiting for it is abandoned before it ended.
struct KillOnDrop(Arc<Live>);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        self.0.kill();
    }
}

/// A process that was started, with its input held open and its output being read.
struct Started {
    live: Arc<Live>,
    stdin: Option<ChildStdin>,
    readers: Option<(Option<Reader>, Option<Reader>)>,
    finished: mpsc::Receiver<()>,
}

impl Started {
    fn new(mut child: Child, captured: bool) -> Self {
        let stdin = child.stdin.take();
        let (done, finished) = mpsc::channel();
        let readers = captured.then(|| {
            let stdout = child.stdout.take().map(|pipe| Reader::start(pipe, done.clone()));
            let stderr = child.stderr.take().map(|pipe| Reader::start(pipe, done.clone()));
            (stdout, stderr)
        });
        Self { live: Arc::new(Live { child: Mutex::new(child) }), stdin, readers, finished }
    }

    /// Wait without holding the thread, on a thread of the runtime's for blocking work: should this future be
    /// dropped (the worker that waits is terminated), the process is killed, which ends that thread's wait.
    async fn ended(self) -> LuteResult<Ended> {
        let _kill = KillOnDrop(Arc::clone(&self.live));
        match tokio::task::spawn_blocking(move || self.finish()).await {
            Ok(ended) => ended,
            // coverage-excluded: a join fails only when `finish` panics (it has no panic) or when the runtime drops
            // the task before it started, and then nothing awaits this
            Err(error) => Err(LuteError::Plain(format!("Process error: {error}"))),
        }
    }

    /// Wait for the process to end, then for its output (see [`DRAIN`]).
    fn finish(mut self) -> LuteResult<Ended> {
        let status = match self.live.wait() {
            Ok(status) => status,
            // coverage-unit-only: only a child reaped behind the wait's back fails the reap (with `SIGCHLD` ignored,
            // before neoc handled it), and neoc handles `SIGCHLD` before its first child starts
            Err(error) => return Err(LuteError::Plain(format!("Process error: {}", strerror(&error)))),
        };
        drop(self.stdin.take());
        let Some((stdout, stderr)) = self.readers.take() else {
            return Ok(Ended { status, stdout: Vec::new(), stderr: Vec::new() });
        };
        let deadline = Instant::now() + DRAIN;
        let pending = usize::from(stdout.is_some()) + usize::from(stderr.is_some());
        for _ in 0..pending {
            let left = deadline.saturating_duration_since(Instant::now());
            if self.finished.recv_timeout(left).is_err() {
                break;
            }
        }
        // the readers are dropped after they are read, which stops them and closes the pipes
        let take = |reader: Option<Reader>, stream: &str| {
            reader.map_or(Ok(Vec::new()), |reader| reader.take(stream))
        };
        Ok(Ended { status, stdout: take(stdout, "stdout")?, stderr: take(stderr, "stderr")? })
    }
}

impl Drop for Started {
    /// A process whose wait never ran or never ended (the call failed, or was abandoned) is killed.
    fn drop(&mut self) {
        self.live.kill();
    }
}

/// What a reader reads: an output pipe.
#[cfg(unix)]
trait Pipe: io::Read + std::os::fd::AsFd + Send + 'static {}
#[cfg(unix)]
impl<T: io::Read + std::os::fd::AsFd + Send + 'static> Pipe for T {}
/// What a reader reads: an output pipe.
#[cfg(not(unix))]
trait Pipe: io::Read + Send + 'static {}
#[cfg(not(unix))]
impl<T: io::Read + Send + 'static> Pipe for T {}

/// One output pipe, read into a buffer on a thread of its own until it closes or the reader is dropped.
struct Reader {
    buffer: Arc<Mutex<Vec<u8>>>,
    failed: Arc<Mutex<Option<io::Error>>>,
    stop: Arc<AtomicBool>,
}

impl Reader {
    fn start(mut pipe: impl Pipe, done: mpsc::Sender<()>) -> Self {
        let buffer = Arc::new(Mutex::new(Vec::new()));
        let failed = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let (into, failure, stopped) = (Arc::clone(&buffer), Arc::clone(&failed), Arc::clone(&stop));
        std::thread::spawn(move || {
            let mut chunk = vec![0; READ_CHUNK];
            let failed = loop {
                if stopped.load(Ordering::Acquire) {
                    break None;
                }
                match read_some(&mut pipe, &mut chunk) {
                    Ok(Some(0)) => break None,
                    Ok(Some(n)) => lock(&into).extend_from_slice(&chunk[..n]),
                    Ok(None) => {}
                    // coverage-unit-only: a signal handler interrupted the wait for the pipe, which no scenario can
                    // aim at this thread
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    // coverage-unit-only: the system failed the read (an I/O error), which no scenario can cause
                    Err(error) => break Some(error),
                }
            };
            *lock(&failure) = failed;
            // the pipe is closed here, as the thread ends
            drop(pipe);
            let _ = done.send(());
        });
        Self { buffer, failed, stop }
    }

    /// What was read so far, or the read's failure as Lute words it (`Process error: stdout read error: <libuv's
    /// text>`).
    fn take(&self, stream: &str) -> LuteResult<Vec<u8>> {
        let failed = lock(&self.failed);
        let Some(error) = failed.as_ref() else { return Ok(std::mem::take(&mut *lock(&self.buffer))) };
        // coverage-unit-only: only a pipe that failed reaches this (see `Reader::start`)
        Err(LuteError::Plain(format!("Process error: {stream} read error: {}", strerror(error))))
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// One read of `pipe`: how much it read (0 once it closed), or `None` when nothing came within [`POLL`] (Unix; a
/// read waits elsewhere).
fn read_some(pipe: &mut impl Pipe, chunk: &mut [u8]) -> io::Result<Option<usize>> {
    #[cfg(unix)]
    if !readable(pipe)? {
        return Ok(None);
    }
    pipe.read(chunk).map(Some)
}

/// Whether a read of `pipe` would not block (it holds data, or is closed), looked at for at most [`POLL`].
#[cfg(unix)]
fn readable(pipe: &impl std::os::fd::AsFd) -> io::Result<bool> {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let mut fds = [PollFd::new(pipe, PollFlags::IN)];
    let timeout = Timespec { tv_sec: 0, tv_nsec: i64::try_from(POLL.as_nanos()).unwrap_or(0) };
    Ok(poll(&mut fds, Some(&timeout))? > 0)
}

/// Lute's result table: `ok` (exit code 0 and no signal), `exitcode`, `stdout`, `stderr` (each `\r\n` made `\n`) and
/// `signal`, the number of the signal that ended the process as a string, absent when none did.
fn result(lua: &Lua, ended: &Ended) -> LuteResult<Table> {
    let (code, signal) = exit_of(ended.status);
    let table = lua.create_table()?;
    table.raw_set("ok", code == 0 && signal.is_none())?;
    // `lua_pushinteger` pushes a Luau number
    #[allow(clippy::cast_precision_loss)]
    table.raw_set("exitcode", code as f64)?;
    table.raw_set("stdout", lua.create_string(crlf_to_lf(&ended.stdout))?)?;
    table.raw_set("stderr", lua.create_string(crlf_to_lf(&ended.stderr))?)?;
    if let Some(signal) = signal {
        table.raw_set("signal", signal.to_string())?;
    }
    Ok(table)
}

/// libuv's `exit_status` and `term_signal`: a process a signal ended has exit status 0.
fn exit_of(status: ExitStatus) -> (i64, Option<i32>) {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt as _;
        if let Some(signal) = status.signal() {
            return (0, Some(signal));
        }
        (status.code().map_or(0, i64::from), None)
    }
    #[cfg(not(unix))]
    {
        // `GetExitCodeProcess`'s `DWORD`
        #[allow(clippy::cast_sign_loss)]
        let code = status.code().map_or(0, |code| i64::from(code as u32));
        (code, None)
    }
}

/// `convertCRLFtoLF`: every `\r` that comes just before a `\n` is dropped.
fn crlf_to_lf(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for (i, byte) in bytes.iter().enumerate() {
        if *byte == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
            continue;
        }
        out.push(*byte);
    }
    out
}

#[cfg(test)]
#[path = "spawn_tests.rs"]
mod tests;
