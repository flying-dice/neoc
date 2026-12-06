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
//! **Waiting.** Lute yields to its scheduler while the process runs. Here, in a coroutine the host resumes
//! ([`lifecycle::host_threads`]: the main chunk, `std:task`'s tasks, `std:thread`'s workers) where the script may
//! yield (`coroutine.isyieldable()`), the call waits without holding the VM, and a call that is abandoned (a worker
//! terminated, an engine shut down) kills its process. Elsewhere it waits in the call: where the script may not
//! yield (the top level of a module `require` loads), and in a coroutine the script resumes itself
//! (`coroutine.wrap`, `coroutine.resume`), which the host would never resume after the wait.
//!
//! **Lifetime.** A process belongs to the script that started it, as `std:process`'s do: it is killed when the call
//! waiting for it is abandoned, when the engine shuts down, and when neoc exits ([`neoc_vm_std::exit`] kills what
//! [`neoc_vm_std::process::track`] was given). Only the process itself: Lute starts it in neoc's own process group,
//! so a Ctrl-C at the terminal reaches it as it reaches neoc.

use std::collections::BTreeMap;
use std::io;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use neoc_vm_core::lifecycle::{self, Life, Role};
use neoc_vm_core::lute::{LuteError, LuteResult};
use neoc_vm_core::mlua::{self, Function, Lua, MultiValue, Table, Value};

use crate::env;
use crate::uv::{blocking, c_str, check_arg, check_string, os_string, strerror};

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

/// The Luau that picks how a call waits and raises what it reports as Lute does: given the native that waits without
/// holding the VM, the one that waits in the call and the coroutines the host resumes
/// ([`lifecycle::host_threads`]), a function that calls the first in a coroutine the host resumes when it may yield
/// there, and the second elsewhere. Each native returns `true` and its values, or `false`, the message and whether it
/// is raised after the caller's position (`luaL_error`'s, which `error` at level 3 gives: above `finish` and the
/// function made here). Luau makes no tail calls, so both frames are always there.
///
/// It runs on the engine's own built-ins ([`on_built_ins`]), so a script that shadows `coroutine` or `error` before
/// it requires the module changes nothing here.
const DISPATCH: &str = r"
local error, isyieldable, running = error, coroutine.isyieldable, coroutine.running
local function finish(ok, ...)
    if ok then
        return ...
    end
    local message, located = ...
    error(message, if located then 3 else 0)
end
return function(waits, blocks, driven)
    return function(...)
        if isyieldable() and driven[running()] then
            return finish(waits(...))
        end
        return finish(blocks(...))
    end
end
";

/// What a native gives [`DISPATCH`]: `true` and the result table, or `false`, the message and whether it is located.
/// An error of the engine itself is raised as it is.
fn outcome(lua: &Lua, result: LuteResult<Table>) -> mlua::Result<MultiValue> {
    let (message, at_caller) = match result {
        Ok(table) => return Ok(MultiValue::from_iter([Value::Boolean(true), Value::Table(table)])),
        Err(LuteError::Engine(error)) => return Err(error),
        Err(LuteError::Plain(message)) => (message, false),
        Err(LuteError::Located(message)) => (message, true),
    };
    Ok(MultiValue::from_iter([
        Value::Boolean(false),
        Value::String(lua.create_string(message)?),
        Value::Boolean(at_caller),
    ]))
}

/// A function of the module that starts a process as `start` reads its arguments and waits for it (see the module
/// docs): without holding the VM where the script may yield, in the call elsewhere.
fn waiting(lua: &Lua, start: fn(&Lua, MultiValue) -> LuteResult<Started>) -> mlua::Result<Function> {
    on_built_ins(lua, || {
        let waits = lifecycle::async_function(lua, Role::Wait, move |lua: Lua, args: MultiValue| {
            // the arguments are read and the process started in the call, as Lute does before it yields
            let started = start(&lua, args);
            async move {
                let ended = match started {
                    Ok(started) => started.ended().await,
                    Err(error) => Err(error),
                };
                outcome(&lua, ended.and_then(|ended| result(&lua, &ended)))
            }
        })?;
        let blocks = lua.create_function(move |lua, args: MultiValue| {
            let ended = start(lua, args).and_then(|started| blocking(|| started.finish()));
            outcome(lua, ended.and_then(|ended| result(lua, &ended)))
        })?;
        let dispatch: Function = lua.load(DISPATCH).set_name("=lute/process").eval()?;
        dispatch.call((waits, blocks, lifecycle::host_threads(lua)?))
    })
}

/// `make` run on the engine's own built-ins, whatever the requiring script set in its globals: what it loads reads
/// them (the Luau of [`DISPATCH`], and mlua's wrapper of an async function, which takes `coroutine.yield` from the
/// globals as it is made). In an engine whose built-ins are read-only, the running coroutine's globals are a table of
/// their own over them while `make` runs, as a module gets ([`neoc_vm_core::engine::module_environment`]); in one
/// whose built-ins stay writable, the globals are the built-ins.
fn on_built_ins<T>(lua: &Lua, make: impl FnOnce() -> mlua::Result<T>) -> mlua::Result<T> {
    let Some(built_ins) = neoc_vm_core::engine::module_environment(lua)? else {
        return make();
    };
    let globals = lua.globals();
    lua.set_globals(built_ins)?;
    let result = make();
    lua.set_globals(globals)?;
    result
}

/// `run(args, options?)`: runs `args[1]` with the rest of `args` as its arguments.
///
/// # Errors
/// Fails when the engine cannot allocate the function.
pub fn run(lua: &Lua) -> mlua::Result<Function> {
    waiting(lua, start_run)
}

/// `system(command, options?)`: runs `command` through the shell: `options.system`, else `$SHELL` (`%COMSPEC%` on
/// Windows), else `/bin/sh` (`cmd.exe`), with `-c` (`/c`).
///
/// # Errors
/// Fails when the engine cannot allocate the function.
pub fn system(lua: &Lua) -> mlua::Result<Function> {
    waiting(lua, start_system)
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
    match command.first() {
        None => return located("process.run requires a non-empty table of arguments"),
        Some(program) if program.is_empty() => {
            return located("process.run requires a non-empty command as the first argument");
        }
        Some(_) => {}
    }
    let options = options(lua, args.next(), "run")?;
    start(lua, command, &options)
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
    let shell = match &options.shell {
        Some(shell) if !shell.is_empty() => shell.clone(),
        // `uv_os_getenv` into Lute's 1024-byte buffer: a longer value does not fit, and the fallback is used
        _ => env::get(variable.as_bytes())
            .filter(|shell| shell.len() < 1024)
            .unwrap_or_else(|| fallback.into()),
    };
    start(lua, vec![shell, flag.into(), command], &options)
}

/// `executionHelper`, up to the wait: starts the process as `options` say and registers it with the engine and with
/// neoc's exit (see the module docs).
fn start(lua: &Lua, argv: Vec<Vec<u8>>, options: &Options) -> LuteResult<Started> {
    let mut argv = argv.into_iter().map(os_string);
    let Some(program) = argv.next() else {
        return located("process.run requires a non-empty table of arguments");
    };
    let mut command = Command::new(program);
    command.args(argv);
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
    // what modules wrote through Rust's streams goes out before what the process writes to a stream it shares
    // (`print` writes through C's `stdout`, buffered as in Lute)
    flush();
    let child =
        command.spawn().or_else(|error| located(format!("Failed to spawn process: {}", strerror(&error))))?;
    let started = Started::new(child, captured);
    neoc_vm_std::process::track(&started.live);
    Life::of(lua).on_shutdown_with(&started.live, |live| live.kill());
    Ok(started)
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
            use rustix::io::Errno;
            use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};
            let pid = Pid::from_child(&lock(&self.child));
            loop {
                match waitid(WaitId::Pid(pid), WaitIdOptions::EXITED | WaitIdOptions::NOWAIT) {
                    Err(Errno::INTR) => {}
                    // ended (or reaped already, by a kill that found it ended): the reap below says how
                    Ok(_) | Err(Errno::CHILD) => break,
                    Err(error) => return Err(error.into()),
                }
            }
            lock(&self.child).wait()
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
        tokio::task::spawn_blocking(move || self.finish())
            .await
            .unwrap_or_else(|error| Err(LuteError::Plain(format!("Process error: {error}"))))
    }

    /// Wait for the process to end, then for its output (see [`DRAIN`]).
    fn finish(mut self) -> LuteResult<Ended> {
        let status = self
            .live
            .wait()
            .map_err(|error| LuteError::Plain(format!("Process error: {}", strerror(&error))))?;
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
        let stdout = take(stdout, "stdout");
        let stderr = take(stderr, "stderr");
        let plain = |error: String| LuteError::Plain(format!("Process error: {error}"));
        Ok(Ended { status, stdout: stdout.map_err(plain)?, stderr: stderr.map_err(plain)? })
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
            while !stopped.load(Ordering::Acquire) {
                #[cfg(unix)]
                match readable(&pipe) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) => {
                        *lock(&failure) = Some(error);
                        break;
                    }
                }
                match pipe.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => lock(&into).extend_from_slice(&chunk[..n]),
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(error) => {
                        *lock(&failure) = Some(error);
                        break;
                    }
                }
            }
            // the pipe is closed here, as the thread ends
            drop(pipe);
            let _ = done.send(());
        });
        Self { buffer, failed, stop }
    }

    /// What was read so far, or the read's failure as Lute words it (`stdout read error: <libuv's text>`).
    fn take(&self, stream: &str) -> Result<Vec<u8>, String> {
        if let Some(error) = lock(&self.failed).as_ref() {
            return Err(format!("{stream} read error: {}", strerror(error)));
        }
        Ok(std::mem::take(&mut *lock(&self.buffer)))
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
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

/// Writes out what Rust's standard streams hold.
fn flush() {
    use std::io::Write as _;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
}

#[cfg(test)]
mod tests {
    use super::crlf_to_lf;

    #[test]
    fn crlf_becomes_lf_and_a_lone_cr_stays() {
        assert_eq!(crlf_to_lf(b"a\r\nb\rc\r"), b"a\nb\rc\r");
        assert_eq!(crlf_to_lf(b"\r\r\n"), b"\r\n");
    }
}
