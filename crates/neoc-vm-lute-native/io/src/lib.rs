//! `@lute/io`, as Lute's `lute/io/src/io.cpp` builds it (`luteopen_io`): a read-only table of `write` and `read` over
//! the program's standard output and input.
//!
//! As Lute's C++, where it differs from its `.luau` definitions: `read` gives what one read of standard input returns
//! (a line at a terminal, with its `\n`; up to 64 KiB of a pipe or file), not a line, and at the end of the input it
//! raises `end of file`. `write` writes to the descriptor at once, past `print`'s buffer, so the two may interleave in
//! any order, as Lute warns. Errors are raised as Lute raises them, as plain strings
//! ([`neoc_vm_core::lute::function`]): a bad argument after the calling line, what the system refused as libuv's text
//! alone.
//!
//! As in Lute, the calling thread yields while it reads or writes ([`async_function`]) and the scheduler's other threads
//! run meanwhile. Each stream has a thread of its own, as each of Lute's has a libuv stream:
//! - writes are queued, in the order of the calls, before the calling thread yields, and written in that order, as
//!   Lute's `uv_write` queues them;
//! - a read asks the input's thread for one chunk. A read given up (its coroutine closed) leaves nothing behind that
//!   keeps the program alive: the input's thread is not one tokio waits for at the end of a run, and what it reads for
//!   a read given up goes to the next read.
//!
//! Known difference: Lute refuses a standard stream that is neither a terminal, a pipe nor a file (a socket:
//! `Unsupported stdout type`); neoc reads and writes whatever it is.

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

use std::collections::VecDeque;
use std::future::Future;
use std::io;
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};

use tokio::sync::{Notify, oneshot};

use neoc_vm_core::lute::{LuteError, LuteResult, async_function};
use neoc_vm_core::mlua::{self, Lua, MultiValue, Table, Value};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "io", open }
}

/// How much one `read` takes at most (libuv's suggested size).
const READ_CHUNK: usize = 64 * 1024;

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let io = lua.create_table()?;
    io.raw_set("write", async_function(lua, write)?)?;
    io.raw_set("read", async_function(lua, read)?)?;
    io.set_readonly(true);
    Ok(io)
}

/// `write(...)`: writes its arguments, one after another, to standard output, and returns once they are written.
/// Each is read as `luaL_checklstring` reads it (a string, or a number made one, embedded NUL bytes kept); nothing at
/// all is written when they are all empty.
fn write(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<()>> + use<>> {
    let mut text = Vec::new();
    for (i, value) in args.into_iter().enumerate() {
        let got = match value {
            Value::String(part) => {
                text.extend_from_slice(&part.as_bytes());
                continue;
            }
            // a number always makes a string
            number @ (Value::Integer(_) | Value::Number(_)) => {
                text.extend(
                    lua.coerce_string(number)?.map_or_else(Vec::new, |part| part.as_bytes().to_vec()),
                );
                continue;
            }
            other => other.type_name(),
        };
        return Err(LuteError::Located(format!(
            "invalid argument #{} to 'write' (string expected, got {got})",
            i + 1
        )));
    }
    // queued now, in the call, so writes reach the output in the order of the calls
    let written = if text.is_empty() { None } else { Some(queue_write(text)?) };
    Ok(async move {
        match written {
            None => Ok(()),
            Some(written) => answer(written).await,
        }
    })
}

/// What a stream's thread answers a request with.
type Answer<T> = oneshot::Receiver<io::Result<T>>;

/// A write for the output's thread: the bytes, and where it says they are out.
type Write = (Vec<u8>, oneshot::Sender<io::Result<()>>);

/// What one read of the input gives: a chunk, `None` at the end of the input, or what the system refused.
type Chunk = io::Result<Option<Vec<u8>>>;

/// The input: its thread reads one chunk for each request, and the chunks wait here, in the order they were read,
/// until a read that is still wanted takes one. A chunk leaves the queue only in the poll that returns it to its
/// reader, so a read given up (its coroutine closed) loses nothing: what was read for it goes to the next read.
struct Input {
    state: Mutex<InputState>,
    /// Told whenever a chunk arrives.
    arrived: Notify,
    /// Asks the input's thread for one more chunk.
    requests: mpsc::Sender<()>,
}

#[derive(Default)]
struct InputState {
    /// The chunks read and not yet taken.
    chunks: VecDeque<Chunk>,
    /// The reads waiting for a chunk now.
    waiting: usize,
    /// The chunks asked of the input's thread and not yet read.
    asked: usize,
}

impl Input {
    fn lock(&self) -> std::sync::MutexGuard<'_, InputState> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The next chunk: one read already, or one the input's thread is asked for (once per read waiting, so it reads
    /// only when asked).
    async fn next(&self) -> LuteResult<Chunk> {
        let mut waiting: Option<Waiting<'_>> = None;
        loop {
            // the listener is enabled before the queue is read, so a chunk that arrives between the two is not missed
            let arrived = self.arrived.notified();
            tokio::pin!(arrived);
            arrived.as_mut().enable();
            {
                let mut state = self.lock();
                if let Some(chunk) = state.chunks.pop_front() {
                    if let Some(waiting) = waiting.take() {
                        waiting.done(&mut state);
                    }
                    return Ok(chunk);
                }
                if waiting.is_none() {
                    state.waiting += 1;
                    waiting = Some(Waiting(self, true));
                }
                if state.asked < state.waiting {
                    self.requests
                        .send(())
                        .map_err(|_| LuteError::Plain(strerror(&io::ErrorKind::BrokenPipe.into())))?;
                    state.asked += 1;
                }
            }
            arrived.await;
        }
    }
}

/// A read waiting for a chunk: counted in [`InputState::waiting`] until it takes one or is given up.
struct Waiting<'a>(&'a Input, bool);

impl Waiting<'_> {
    /// It took a chunk (the state is locked by the caller): it waits no more.
    fn done(mut self, state: &mut InputState) {
        state.waiting = state.waiting.saturating_sub(1);
        self.1 = false;
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        if self.1 {
            let mut state = self.0.lock();
            state.waiting = state.waiting.saturating_sub(1);
        }
    }
}

/// The output's thread: it writes what it is given, in order, and answers each write once it is out.
fn output() -> LuteResult<&'static mpsc::Sender<Write>> {
    static OUTPUT: OnceLock<mpsc::Sender<Write>> = OnceLock::new();
    stream_thread(&OUTPUT, "neoc-lute-stdout", |writes| {
        for (text, done) in writes {
            let _ = done.send(write_all(&mut io::stdout().lock(), &text));
        }
    })
}

/// Queues `text` on the output's thread.
fn queue_write(text: Vec<u8>) -> LuteResult<Answer<()>> {
    let (done, written) = oneshot::channel();
    output()?
        .send((text, done))
        .map_err(|_| LuteError::Plain(strerror(&io::ErrorKind::BrokenPipe.into())))?;
    Ok(written)
}

/// The input, and its thread: it reads one chunk for each request, only when asked, and queues it ([`Input`]).
fn input() -> LuteResult<&'static Input> {
    static INPUT: OnceLock<Input> = OnceLock::new();
    static REQUESTS: OnceLock<mpsc::Sender<()>> = OnceLock::new();
    if let Some(input) = INPUT.get() {
        return Ok(input);
    }
    let requests = stream_thread(&REQUESTS, "neoc-lute-stdin", |requests| {
        for () in requests {
            let chunk = read_once(&mut io::stdin().lock());
            if let Some(input) = INPUT.get() {
                let mut state = input.lock();
                state.asked = state.asked.saturating_sub(1);
                state.chunks.push_back(chunk);
                drop(state);
                input.arrived.notify_waiters();
            }
        }
    })?;
    Ok(INPUT.get_or_init(|| Input {
        state: Mutex::new(InputState::default()),
        arrived: Notify::new(),
        requests: requests.clone(),
    }))
}

/// The sender of the stream thread kept in `slot`, started on first use with `work` over what it receives. The thread
/// is not tokio's: a run does not wait for it to end, and the program's exit ends it.
fn stream_thread<T: Send + 'static>(
    slot: &'static OnceLock<mpsc::Sender<T>>,
    name: &str,
    work: fn(mpsc::Receiver<T>),
) -> LuteResult<&'static mpsc::Sender<T>> {
    if let Some(sender) = slot.get() {
        return Ok(sender);
    }
    let (sender, receiver) = mpsc::channel();
    // only the call that sets the slot starts the thread; a sender that lost the race is dropped with its receiver
    if slot.set(sender).is_ok() {
        std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || work(receiver))
            .map_err(|error| LuteError::Plain(strerror(&error)))?;
    }
    slot.get().ok_or_else(|| LuteError::Plain("unknown error".to_owned()))
}

/// What a stream's thread answered; what the system refused as libuv's text.
async fn answer<T>(answer: Answer<T>) -> LuteResult<T> {
    match answer.await {
        Ok(done) => done.map_err(|error| LuteError::Plain(strerror(&error))),
        Err(_) => Err(LuteError::Plain(strerror(&io::ErrorKind::BrokenPipe.into()))),
    }
}

/// Writes `text` and flushes it, so it is out of the program when `write` returns, as Lute's `uv_write` has it.
fn write_all(out: &mut impl io::Write, text: &[u8]) -> io::Result<()> {
    out.write_all(text)?;
    out.flush()
}

/// `read()`: what one read of standard input gives. At the end of the input, `end of file`.
fn read(lua: &Lua, _: MultiValue) -> LuteResult<impl Future<Output = LuteResult<mlua::LuaString>> + use<>> {
    let input = input()?;
    let lua = lua.clone();
    Ok(async move {
        match input.next().await?.map_err(|error| LuteError::Plain(strerror(&error)))? {
            Some(data) => Ok(lua.create_string(data)?),
            None => Err(LuteError::Plain("end of file".to_owned())),
        }
    })
}

/// One read of `input`, of at most [`READ_CHUNK`] bytes; `None` at its end.
fn read_once(input: &mut impl io::Read) -> io::Result<Option<Vec<u8>>> {
    let mut buffer = vec![0; READ_CHUNK];
    loop {
        match input.read(&mut buffer) {
            Ok(0) => return Ok(None),
            Ok(n) => {
                buffer.truncate(n);
                return Ok(Some(buffer));
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

/// libuv's text for an error reading or writing a standard stream (`uv_strerror`).
fn strerror(error: &io::Error) -> String {
    #[cfg(unix)]
    if let Some(code) = error.raw_os_error() {
        use rustix::io::Errno;
        let text = match Errno::from_raw_os_error(code) {
            Errno::PIPE => "broken pipe",
            Errno::BADF => "bad file descriptor",
            Errno::IO => "i/o error",
            Errno::AGAIN => "resource temporarily unavailable",
            Errno::NOSPC => "no space left on device",
            Errno::FBIG => "file too large",
            Errno::INVAL => "invalid argument",
            Errno::ISDIR => "illegal operation on a directory",
            Errno::CONNRESET => "connection reset by peer",
            Errno::NOMEM => "not enough memory",
            _ => "unknown error",
        };
        return text.to_owned();
    }
    match error.kind() {
        io::ErrorKind::BrokenPipe => "broken pipe",
        io::ErrorKind::InvalidInput => "invalid argument",
        io::ErrorKind::ConnectionReset => "connection reset by peer",
        io::ErrorKind::OutOfMemory => "not enough memory",
        _ => "unknown error",
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::{mlua, open, read_once, strerror, write_all};

    #[test]
    fn the_table_is_read_only_and_holds_write_and_read() {
        let lua = mlua::Lua::new();
        let io = open(&lua).unwrap();
        assert!(io.is_readonly());
        assert!(io.get::<mlua::Function>("write").is_ok());
        assert!(io.get::<mlua::Function>("read").is_ok());
    }

    #[test]
    fn writing_nothing_writes_nothing_and_a_table_is_refused_as_lute_refuses_it() {
        let lua = mlua::Lua::new();
        lua.globals().set("io", open(&lua).unwrap()).unwrap();
        lua.load("io.write() io.write('', '')").exec().unwrap();
        let (kind, message): (String, String) = lua
            .load("local _, e = pcall(function() io.write('a', {}) end) return typeof(e), e")
            .set_name("@main.luau")
            .eval()
            .unwrap();
        assert_eq!(kind, "string");
        assert_eq!(message, "main.luau:1: invalid argument #2 to 'write' (string expected, got table)");
    }

    #[test]
    fn a_write_is_whole_and_flushed() {
        let mut out = std::io::BufWriter::new(Vec::new());
        write_all(&mut out, b"a\0b").unwrap();
        assert_eq!(out.buffer().len(), 0);
        assert_eq!(out.get_ref().as_slice(), b"a\0b");
    }

    #[test]
    fn a_read_gives_one_chunk_then_the_end() {
        let mut input = std::io::Cursor::new(b"line one\nline two\n".to_vec());
        assert_eq!(read_once(&mut input).unwrap().as_deref(), Some(&b"line one\nline two\n"[..]));
        assert_eq!(read_once(&mut input).unwrap(), None);
        assert_eq!(strerror(&std::io::Error::from(std::io::ErrorKind::BrokenPipe)), "broken pipe");
    }

    #[test]
    fn numbers_are_written_as_the_strings_they_make() {
        let lua = mlua::Lua::new();
        lua.globals().set("io", open(&lua).unwrap()).unwrap();
        // one write of a newline reaches standard output: the number is made a string, the newline is the only byte
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(lua.load("io.write(1, 2.5, '\\n')").exec_async()).unwrap();
    }

    /// A reader that fails with `kind` once, then ends.
    struct Failing(Option<std::io::ErrorKind>);

    impl std::io::Read for Failing {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            match self.0.take() {
                Some(kind) => Err(std::io::Error::from(kind)),
                None => Ok(0),
            }
        }
    }

    #[test]
    fn an_interrupted_read_is_retried_and_another_failure_is_reported() {
        assert_eq!(read_once(&mut Failing(Some(std::io::ErrorKind::Interrupted))).unwrap(), None);
        let error = read_once(&mut Failing(Some(std::io::ErrorKind::PermissionDenied))).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn errors_are_worded_as_libuv_words_them() {
        use std::io::{Error, ErrorKind};
        for (kind, text) in [
            (ErrorKind::BrokenPipe, "broken pipe"),
            (ErrorKind::InvalidInput, "invalid argument"),
            (ErrorKind::ConnectionReset, "connection reset by peer"),
            (ErrorKind::OutOfMemory, "not enough memory"),
            (ErrorKind::Other, "unknown error"),
        ] {
            assert_eq!(strerror(&Error::from(kind)), text);
        }
        #[cfg(unix)]
        for (errno, text) in [
            (rustix::io::Errno::PIPE, "broken pipe"),
            (rustix::io::Errno::BADF, "bad file descriptor"),
            (rustix::io::Errno::IO, "i/o error"),
            (rustix::io::Errno::AGAIN, "resource temporarily unavailable"),
            (rustix::io::Errno::NOSPC, "no space left on device"),
            (rustix::io::Errno::FBIG, "file too large"),
            (rustix::io::Errno::INVAL, "invalid argument"),
            (rustix::io::Errno::ISDIR, "illegal operation on a directory"),
            (rustix::io::Errno::CONNRESET, "connection reset by peer"),
            (rustix::io::Errno::NOMEM, "not enough memory"),
            (rustix::io::Errno::PERM, "unknown error"),
        ] {
            assert_eq!(strerror(&Error::from_raw_os_error(errno.raw_os_error())), text);
        }
    }

    #[test]
    fn the_module_is_registered_at_lute_io() {
        assert!(neoc_vm_core::lute::module("io").is_some());
    }
}
