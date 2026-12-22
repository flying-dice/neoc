//! `@lute/io`, as Lute's `lute/io/src/io.cpp` builds it (`luteopen_io`): a read-only table of `write` and `read` over
//! the program's standard output and input.
//!
//! As Lute's C++, where it differs from its `.luau` definitions: `read` gives what one read of standard input returns
//! (a line at a terminal, with its `\n`; up to 64 KiB of a pipe or file), not a line, and at the end of the input it
//! raises `end of file`. `write` writes to the descriptor at once, past `print`'s buffer, so in Lute the two may
//! interleave in any order; the `neoc` command sends each printed line out at once too (its story 024). Errors are raised as Lute raises them, as plain strings
//! ([`neoc_vm_core::lute::function`]): a bad argument after the calling line, what the system refused as libuv's text
//! alone.
//!
//! As in Lute, the calling thread yields while it reads or writes ([`async_function`]) and the scheduler's other threads
//! run meanwhile. Each stream has a thread of its own, as each of Lute's has a libuv stream:
//! - writes are queued, in the order of the calls, before the calling thread yields, and written in that order, as
//!   Lute's `uv_write` queues them;
//! - a read asks the input's thread for one chunk, and the chunks go to the reads in the order they were called: each
//!   to the oldest read still waiting. A read always waits for a turn of the scheduler, as Lute's read waits for its
//!   loop, so a read given up in the step it was made in never takes a chunk. A read given up (its coroutine closed,
//!   its task cancelled) leaves nothing behind that keeps the program alive: the input's thread is not one tokio
//!   waits for at the end of a run, and what it reads for a read given up goes to the next read.
//!
//! Known difference: Lute refuses a standard stream that is neither a terminal, a pipe nor a file (a socket:
//! `Unsupported stdout type`); neoc reads and writes whatever it is.

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::task::{Context, Poll, Waker};

use tokio::sync::oneshot;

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
    let written = if text.is_empty() { None } else { Some(queue_write(output()?, text)?) };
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
/// for the reads. Each read takes its place in line when it is called, and a chunk goes to the oldest read still
/// waiting: a read the script gave up (its coroutine closed, its task cancelled: its future is dropped) leaves the
/// line, and what was read for it goes to the next read. A chunk leaves the queue only in the poll that returns it to
/// its reader, so nothing read is lost.
struct Input {
    state: Mutex<InputState>,
    /// Asks the input's thread for one more chunk.
    requests: mpsc::Sender<()>,
}

#[derive(Default)]
struct InputState {
    /// The chunks read and not yet taken.
    chunks: VecDeque<Chunk>,
    /// The reads in line, by number: the waker of the thread waiting in each, once it has been polled. A read's own
    /// entry is found by its number, never by a walk over the line.
    waiting: HashMap<u64, Option<Waker>>,
    /// The numbers of the reads in line, oldest first: only the oldest takes a chunk. A read given up leaves its
    /// number behind until it comes to the front, or until those left behind are half the line (and at least
    /// [`MIN_COMPACT`]), when they are cleared out in one pass.
    line: VecDeque<u64>,
    /// The number of the last read made.
    last_reader: u64,
    /// The chunks asked of the input's thread and not yet read.
    asked: usize,
}

/// The fewest numbers left behind in the line that are cleared out at once.
const MIN_COMPACT: usize = 64;

impl InputState {
    /// The number of the oldest read still waiting; the numbers left behind before it are cleared away.
    fn oldest(&mut self) -> Option<u64> {
        while let Some(&id) = self.line.front() {
            if self.waiting.contains_key(&id) {
                return Some(id);
            }
            self.line.pop_front();
        }
        None
    }

    /// Wake the oldest read if a chunk is there for it.
    fn wake_oldest(&mut self) {
        if !self.chunks.is_empty()
            && let Some(id) = self.oldest()
            && let Some(waker) = self.waiting.get_mut(&id).and_then(Option::take)
        {
            waker.wake();
        }
    }
}

impl Input {
    fn new(requests: mpsc::Sender<()>) -> Self {
        Self { state: Mutex::new(InputState::default()), requests }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, InputState> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A read, in line from now. The input's thread is asked for one more chunk unless one is read or asked for it
    /// already, so it reads only when asked.
    fn read(&self) -> LuteResult<Read<'_>> {
        let mut state = self.lock();
        if state.chunks.len() + state.asked <= state.waiting.len() {
            self.requests
                .send(())
                // coverage-unit-only: the input's thread never ends while the program runs, so no script finds its channel closed. Unit test: `tests::a_stream_whose_thread_is_gone_is_a_broken_pipe`
                .map_err(|_| LuteError::Plain(strerror(&io::ErrorKind::BrokenPipe.into())))?;
            state.asked += 1;
        }
        state.last_reader += 1;
        let id = state.last_reader;
        state.waiting.insert(id, None);
        state.line.push_back(id);
        Ok(Read { input: self, id, polled: false, done: false })
    }

    /// A chunk the input's thread read: it waits for the oldest read.
    fn arrive(&self, chunk: Chunk) {
        let mut state = self.lock();
        state.asked = state.asked.saturating_sub(1);
        state.chunks.push_back(chunk);
        state.wake_oldest();
    }
}

/// The future of a read: the next chunk, once this read is the oldest in line.
struct Read<'a> {
    input: &'a Input,
    id: u64,
    /// It has been polled once. The first poll always waits, as Lute's read does: its chunk is delivered by a turn of
    /// its loop, never in the call, so a chunk already read (the input's thread is fast) is not taken before the
    /// calling thread has yielded, and a read given up in the same step of the VM is still given up, not served.
    polled: bool,
    /// It took its chunk: it is out of the line.
    done: bool,
}

impl Future for Read<'_> {
    type Output = Chunk;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Chunk> {
        let id = self.id;
        let first = !std::mem::replace(&mut self.polled, true);
        let mut state = self.input.lock();
        if !first
            && state.oldest() == Some(id)
            && let Some(chunk) = state.chunks.pop_front()
        {
            state.line.pop_front();
            state.waiting.remove(&id);
            state.wake_oldest();
            drop(state);
            self.done = true;
            return Poll::Ready(chunk);
        }
        state.waiting.insert(id, Some(cx.waker().clone()));
        let waiting_chunk = first && !state.chunks.is_empty() && state.oldest() == Some(id);
        drop(state);
        if waiting_chunk {
            // a chunk is there already and this read is first in line: the next turn of the scheduler takes it (the
            // reads behind it are woken as it goes, and one that arrives later wakes the oldest)
            cx.waker().wake_by_ref();
        }
        Poll::Pending
    }
}

impl Drop for Read<'_> {
    /// A read given up leaves the line; the chunk that waited for it goes to the next.
    fn drop(&mut self) {
        if self.done {
            return;
        }
        let mut state = self.input.lock();
        state.waiting.remove(&self.id);
        if state.line.front() == Some(&self.id) {
            state.line.pop_front();
            state.wake_oldest();
        } else if state.line.len() - state.waiting.len() >= MIN_COMPACT.max(state.waiting.len()) {
            let InputState { line, waiting, .. } = &mut *state;
            line.retain(|id| waiting.contains_key(id));
        }
    }
}

/// The output's thread: it writes what it is given, in order, and answers each write once it is out.
fn output() -> LuteResult<&'static mpsc::Sender<Write>> {
    static OUTPUT: OnceLock<mpsc::Sender<Write>> = OnceLock::new();
    let mut made = None;
    let output = OUTPUT.get_or_init(|| {
        let (output, writes) = mpsc::channel();
        made = Some(writes);
        output
    });
    // only the call that made the channel starts the thread
    if let Some(writes) = made {
        stream_thread("neoc-lute-stdout", move || {
            for (text, done) in writes {
                let _ = done.send(write_all(&mut io::stdout().lock(), &text));
            }
        })?;
    }
    Ok(output)
}

/// Queues `text` on the output's thread, reached through `output`.
fn queue_write(output: &mpsc::Sender<Write>, text: Vec<u8>) -> LuteResult<Answer<()>> {
    let (done, written) = oneshot::channel();
    output.send((text, done)).map_err(|_| LuteError::Plain(strerror(&io::ErrorKind::BrokenPipe.into())))?;
    Ok(written)
}

/// The input, and its thread: it reads one chunk for each request, only when asked, and queues it ([`Input`]).
fn input() -> LuteResult<&'static Input> {
    static INPUT: OnceLock<Input> = OnceLock::new();
    let mut made = None;
    let input = INPUT.get_or_init(|| {
        let (asks, requests) = mpsc::channel();
        made = Some(requests);
        Input::new(asks)
    });
    // only the call that made the input starts the thread
    if let Some(requests) = made {
        stream_thread("neoc-lute-stdin", move || {
            for () in requests {
                input.arrive(read_once(&mut io::stdin().lock()));
            }
        })?;
    }
    Ok(input)
}

/// Start a stream's thread, named `name`, doing `work`. The thread is not tokio's: a run does not wait for it to end,
/// and the program's exit ends it.
fn stream_thread(name: &str, work: impl FnOnce() + Send + 'static) -> LuteResult<()> {
    let spawned = std::thread::Builder::new().name(name.to_owned()).spawn(work);
    // its error is the system refusing a thread, which no test can make it do
    spawned.map(drop).map_err(|error| LuteError::Plain(strerror(&error)))
}

/// What a stream's thread answered; what the system refused as libuv's text.
async fn answer<T>(answer: Answer<T>) -> LuteResult<T> {
    match answer.await {
        Ok(done) => done.map_err(|error| LuteError::Plain(strerror(&error))),
        // coverage-unit-only: a stream's thread answers every write it takes and lasts as long as the program, so it never drops one unanswered. Unit test: `tests::a_stream_whose_thread_is_gone_is_a_broken_pipe`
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
    read_from(lua, input()?)
}

/// `read` of `input`: the read takes its place in line in the call, so reads get their chunks in the order of the
/// calls.
fn read_from(
    lua: &Lua,
    input: &'static Input,
) -> LuteResult<impl Future<Output = LuteResult<mlua::LuaString>> + use<>> {
    let reading = input.read()?;
    let lua = lua.clone();
    Ok(async move {
        match reading.await.map_err(|error| LuteError::Plain(strerror(&error)))? {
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
            // coverage-unit-only: a read interrupted by a signal cannot be made from outside a test that owns the stream. Unit test: `tests::an_interrupted_read_is_retried_and_another_failure_is_reported`
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

/// libuv's wording of the system's error codes that a standard stream gives.
#[cfg(unix)]
const ERRNO_TEXTS: &[(rustix::io::Errno, &str)] = &[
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
];

/// The same, for an error made without a system code.
const KIND_TEXTS: &[(io::ErrorKind, &str)] = &[
    (io::ErrorKind::BrokenPipe, "broken pipe"),
    (io::ErrorKind::InvalidInput, "invalid argument"),
    (io::ErrorKind::ConnectionReset, "connection reset by peer"),
    (io::ErrorKind::OutOfMemory, "not enough memory"),
];

/// libuv's text for an error reading or writing a standard stream (`uv_strerror`).
fn strerror(error: &io::Error) -> String {
    errno_text(error).unwrap_or_else(|| kind_text(error.kind())).to_owned()
}

/// The text of the system's error code `error` carries, if it carries one (every error the streams give on unix).
#[cfg(unix)]
fn errno_text(error: &io::Error) -> Option<&'static str> {
    let errno = rustix::io::Errno::from_raw_os_error(error.raw_os_error()?);
    Some(ERRNO_TEXTS.iter().find(|(known, _)| *known == errno).map_or("unknown error", |(_, text)| text))
}

/// Where there are no codes to read: every error carries its kind alone.
#[cfg(not(unix))]
fn errno_text(_: &io::Error) -> Option<&'static str> {
    None
}

#[rustfmt::skip]
fn kind_text(kind: io::ErrorKind) -> &'static str { KIND_TEXTS.iter().find(|(known, _)| *known == kind).map_or("unknown error", |(_, text)| text) } // coverage-unit-only except windows: on unix the streams' errors carry a system code, and the only error made without one is a closed channel; on Windows `errno_text` gives none, so a write to a closed pipe reaches it. Unit test: `tests::errors_are_worded_as_libuv_words_them`

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
