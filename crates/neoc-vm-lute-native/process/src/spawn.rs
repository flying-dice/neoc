//! `run` and `system`, as Lute's `run`, `system`, `parseOptions` and `executionHelper` build them: start a program,
//! wait for it to end, and give back how it ended and what it wrote.
//!
//! As Lute's `uv_spawn` with the `"default"` streams: the process's input is a pipe nothing is written to, held open
//! until it ends; its output and errors are pipes read as they fill, and the result holds what was read, with each
//! `\r\n` made `\n`. Lute stops reading when the process ends; here the readers are given until the pipes close, or
//! [`DRAIN`] after the end when something the process started keeps them open, so nothing the process wrote before
//! it ended is lost to the race between its end and the last read.
//!
//! As in Lute, the calling thread yields while the process runs
//! ([`async_function`](neoc_vm_core::lute::async_function)): the wait runs on tokio's blocking pool and the scheduler's
//! other threads run meanwhile. What can be refused before the process starts (arguments, options, a failed spawn) is raised in the call,
//! after the calling line.

use std::collections::BTreeMap;
use std::future::Future;
use std::io;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use neoc_vm_core::lute::{LuteError, LuteResult};
use neoc_vm_core::mlua::{Lua, MultiValue, Table, Value};

use crate::env;
use crate::uv::{c_str, check_arg, check_string, os_string, strerror};

/// How long the readers of a process's output are given after it ended, when something it started still holds its
/// pipes open.
const DRAIN: Duration = Duration::from_millis(500);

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

/// `run(args, options?)`: runs `args[1]` with the rest of `args` as its arguments.
pub fn run(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<Table>> + use<>> {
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
    execute(lua, command, &options)
}

/// `system(command, options?)`: runs `command` through the shell: `options.system`, else `$SHELL` (`%COMSPEC%` on
/// Windows), else `/bin/sh` (`cmd.exe`), with `-c` (`/c`).
pub fn system(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<Table>> + use<>> {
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
    execute(lua, vec![shell, flag.into(), command], &options)
}

/// `executionHelper`: starts the process as `options` say; the future waits for it and makes the result table.
fn execute(
    lua: &Lua,
    argv: Vec<Vec<u8>>,
    options: &Options,
) -> LuteResult<impl Future<Output = LuteResult<Table>> + use<>> {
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
    let lua = lua.clone();
    Ok(async move {
        let ended = match tokio::task::spawn_blocking(move || wait(child, captured)).await {
            Ok(ended) => ended.map_err(|error| LuteError::Plain(format!("Process error: {error}")))?,
            Err(error) => return Err(LuteError::Plain(format!("Process error: {error}"))),
        };
        result(&lua, &ended)
    })
}

/// How a process ended and what it wrote.
struct Ended {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// One output pipe, read into a buffer on a thread of its own until it closes.
struct Reader {
    buffer: Arc<Mutex<Vec<u8>>>,
    failed: Arc<Mutex<Option<io::Error>>>,
}

impl Reader {
    fn start(mut pipe: impl io::Read + Send + 'static, done: mpsc::Sender<()>) -> Self {
        let buffer = Arc::new(Mutex::new(Vec::new()));
        let failed = Arc::new(Mutex::new(None));
        let (into, failure) = (Arc::clone(&buffer), Arc::clone(&failed));
        std::thread::spawn(move || {
            let mut chunk = vec![0; READ_CHUNK];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        into.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(&chunk[..n]);
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(error) => {
                        *failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
                        break;
                    }
                }
            }
            let _ = done.send(());
        });
        Self { buffer, failed }
    }

    /// What was read so far, or the read's failure as Lute words it (`stdout read error: <libuv's text>`).
    fn take(&self, stream: &str) -> Result<Vec<u8>, String> {
        if let Some(error) = self.failed.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            return Err(format!("{stream} read error: {}", strerror(error)));
        }
        Ok(std::mem::take(&mut *self.buffer.lock().unwrap_or_else(PoisonError::into_inner)))
    }
}

/// Waits for `child` to end, reading its output and errors when they are `captured`; its input, a pipe, is held open
/// until then.
fn wait(mut child: Child, captured: bool) -> Result<Ended, String> {
    let stdin: Option<ChildStdin> = child.stdin.take();
    let (done, finished) = mpsc::channel();
    let readers = captured.then(|| {
        let stdout = child.stdout.take().map(|pipe| Reader::start(pipe, done.clone()));
        let stderr = child.stderr.take().map(|pipe| Reader::start(pipe, done.clone()));
        (stdout, stderr)
    });
    drop(done);
    let status = child.wait().map_err(|error| strerror(&error))?;
    drop(stdin);
    let Some((stdout, stderr)) = readers else {
        return Ok(Ended { status, stdout: Vec::new(), stderr: Vec::new() });
    };
    let deadline = Instant::now() + DRAIN;
    let pending = usize::from(stdout.is_some()) + usize::from(stderr.is_some());
    for _ in 0..pending {
        let left = deadline.saturating_duration_since(Instant::now());
        if finished.recv_timeout(left).is_err() {
            break;
        }
    }
    let take =
        |reader: Option<Reader>, stream: &str| reader.map_or(Ok(Vec::new()), |reader| reader.take(stream));
    Ok(Ended { status, stdout: take(stdout, "stdout")?, stderr: take(stderr, "stderr")? })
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
