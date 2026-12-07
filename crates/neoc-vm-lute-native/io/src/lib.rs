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
//! - a read asks the input's thread for one chunk, and the chunks go to the reads in the order they were called: each
//!   to the oldest read still waiting. A read given up (its coroutine closed, its task cancelled) leaves nothing behind
//!   that keeps the program alive: the input's thread is not one tokio waits for at the end of a run, and what it reads
//!   for a read given up goes to the next read.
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
                .map_err(|_| LuteError::Plain(strerror(&io::ErrorKind::BrokenPipe.into())))?;
            state.asked += 1;
        }
        state.last_reader += 1;
        let id = state.last_reader;
        state.waiting.insert(id, None);
        state.line.push_back(id);
        Ok(Read { input: self, id, done: false })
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
    /// It took its chunk: it is out of the line.
    done: bool,
}

impl Future for Read<'_> {
    type Output = Chunk;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Chunk> {
        let id = self.id;
        let mut state = self.input.lock();
        if state.oldest() == Some(id)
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
    use super::{
        Input, LuteError, answer, mlua, open, queue_write, read_from, read_once, strerror, write_all,
    };
    use std::future::Future;
    use std::pin::pin;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Context, Poll, Wake, Waker};

    /// A waker that counts its wakes.
    struct Counting(AtomicUsize);

    impl Wake for Counting {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn counting() -> (Arc<Counting>, Waker) {
        let count = Arc::new(Counting(AtomicUsize::new(0)));
        (count.clone(), Waker::from(count))
    }

    /// An input fed by the test, and the requests its thread would get.
    fn fed() -> (Input, std::sync::mpsc::Receiver<()>) {
        let (requests, asked) = std::sync::mpsc::channel();
        (Input::new(requests), asked)
    }

    fn chunk(text: &str) -> Vec<u8> {
        text.as_bytes().to_vec()
    }

    fn taken(polled: Poll<super::Chunk>) -> Option<Vec<u8>> {
        match polled {
            Poll::Ready(Ok(Some(data))) => Some(data),
            _ => None,
        }
    }

    /// Each chunk goes to the oldest read still waiting, whichever thread is resumed first, and only the oldest read
    /// is woken for it (several readers once raced for each chunk, and a newer one could take it).
    #[test]
    fn each_chunk_goes_to_the_oldest_read_still_waiting() {
        let (input, asked) = fed();
        let (first_woken, first_waker) = counting();
        let (second_woken, second_waker) = counting();
        let mut first = pin!(input.read().unwrap());
        let mut second = pin!(input.read().unwrap());
        assert!(first.as_mut().poll(&mut Context::from_waker(&first_waker)).is_pending());
        assert!(second.as_mut().poll(&mut Context::from_waker(&second_waker)).is_pending());
        assert_eq!(asked.try_iter().count(), 2, "one chunk is asked for each read");

        input.arrive(Ok(Some(chunk("one"))));
        assert_eq!((first_woken.0.load(Ordering::SeqCst), second_woken.0.load(Ordering::SeqCst)), (1, 0));
        // the newer read is polled first: the chunk is not its own
        assert!(second.as_mut().poll(&mut Context::from_waker(&second_waker)).is_pending());
        assert_eq!(
            taken(first.as_mut().poll(&mut Context::from_waker(&first_waker))).as_deref(),
            Some(&b"one"[..])
        );

        input.arrive(Ok(Some(chunk("two"))));
        assert_eq!(second_woken.0.load(Ordering::SeqCst), 1);
        assert_eq!(
            taken(second.as_mut().poll(&mut Context::from_waker(&second_waker))).as_deref(),
            Some(&b"two"[..])
        );
    }

    /// A read given up (its future dropped: its coroutine closed, its task cancelled) leaves the line: the chunk read
    /// for it goes to the next read, which is woken for it, and a read made after a chunk is waiting asks for none.
    #[test]
    fn a_read_given_up_passes_its_chunk_to_the_next() {
        let (input, asked) = fed();
        let (_, first_waker) = counting();
        let (second_woken, second_waker) = counting();
        let mut first = Box::pin(input.read().unwrap());
        let mut second = pin!(input.read().unwrap());
        assert!(first.as_mut().poll(&mut Context::from_waker(&first_waker)).is_pending());
        assert!(second.as_mut().poll(&mut Context::from_waker(&second_waker)).is_pending());
        input.arrive(Ok(Some(chunk("one"))));
        input.arrive(Ok(Some(chunk("two"))));
        drop(first);
        assert_eq!(second_woken.0.load(Ordering::SeqCst), 1, "the next read is woken for the chunk");
        assert_eq!(
            taken(second.as_mut().poll(&mut Context::from_waker(&second_waker))).as_deref(),
            Some(&b"one"[..])
        );
        assert_eq!(asked.try_iter().count(), 2);
        let mut third = pin!(input.read().unwrap());
        assert_eq!(asked.try_iter().count(), 0, "a chunk waits already");
        assert_eq!(
            taken(third.as_mut().poll(&mut Context::from_waker(&second_waker))).as_deref(),
            Some(&b"two"[..])
        );
    }

    /// Through the scheduler, as a script reads: of four threads reading, the first closed and the third a task
    /// cancelled, the chunks go to the second and the fourth, in that order.
    #[test]
    fn a_closed_or_cancelled_reader_gets_no_chunk_and_the_others_get_theirs_in_order() {
        let (input, asked) = fed();
        let input: &'static Input = Box::leak(Box::new(input));
        let lua = neoc_vm_core::make_engine().unwrap();
        let read =
            neoc_vm_core::lute::async_function(&lua, move |lua, _: mlua::MultiValue| read_from(lua, input))
                .unwrap();
        let arrive = lua
            .create_function(move |_, text: String| {
                input.arrive(Ok(Some(chunk(&text))));
                Ok(())
            })
            .unwrap();
        let spawn = lua
            .create_function(|lua, body: mlua::Function| {
                let thread = lua.create_thread(body)?;
                neoc_vm_core::scheduler::resume_now(lua, thread.clone(), mlua::MultiValue::new())?;
                Ok(thread)
            })
            .unwrap();
        let spawn_task = lua
            .create_function(|lua, body: mlua::Function| {
                let task = neoc_vm_core::scheduler::spawn(lua, body, mlua::MultiValue::new())?;
                lua.create_function(move |_, ()| Ok(task.cancel()))
            })
            .unwrap();
        let globals = lua.globals();
        globals.set("read", read).unwrap();
        globals.set("arrive", arrive).unwrap();
        globals.set("spawn", spawn).unwrap();
        globals.set("spawn_task", spawn_task).unwrap();
        let main = lua
            .load(
                r#"
                log = {}
                local a = spawn(function() table.insert(log, "a " .. read()) end)
                spawn(function() table.insert(log, "b " .. read()) end)
                local cancel_c = spawn_task(function() table.insert(log, "c " .. read()) end)
                spawn(function() table.insert(log, "d " .. read()) end)
                coroutine.close(a)
                assert(cancel_c())
                arrive("one")
                arrive("two")
                "#,
            )
            .set_name("@main.luau")
            .into_function()
            .unwrap();
        let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        runtime
            .block_on(async {
                tokio::time::timeout(
                    std::time::Duration::from_secs(10),
                    neoc_vm_core::scheduler::Scheduler::run(&lua, main),
                )
                .await
            })
            .expect("the run ended")
            .unwrap();
        let log: Vec<String> = lua.load("return log").eval().unwrap();
        assert_eq!(log, ["b one", "d two"]);
        assert_eq!(asked.try_iter().count(), 4);
    }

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

    /// Many reads in line are made, polled and given up without a walk over the line for each (each read once
    /// scanned all the older ones to keep its waker, and again to leave the line: 100,000 reads took minutes). The
    /// numbers the reads given up leave behind are cleared out as they pile up, and the read left still gets the
    /// next chunk. The bound is generous, for a debug build under load.
    #[test]
    fn many_reads_in_line_are_made_and_given_up_without_a_walk_over_the_line() {
        let (input, asked) = fed();
        let (_, waker) = counting();
        let started = std::time::Instant::now();
        let mut reads: Vec<_> = (0..100_000).map(|_| Box::pin(input.read().unwrap())).collect();
        for read in &mut reads {
            assert!(read.as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
        }
        let mut first = reads.swap_remove(0);
        // the newest first: none of them is at the front of the line
        while let Some(read) = reads.pop() {
            drop(read);
        }
        let took = started.elapsed();
        assert!(took < std::time::Duration::from_secs(5), "100,000 reads took {took:?}");
        let left = input.lock().line.len();
        assert!(left <= super::MIN_COMPACT, "{left} numbers of reads given up are still in line");
        input.arrive(Ok(Some(chunk("one"))));
        assert_eq!(
            taken(first.as_mut().poll(&mut Context::from_waker(&waker))).as_deref(),
            Some(&b"one"[..])
        );
        assert_eq!(asked.try_iter().count(), 100_000);
    }

    /// A `@neoc/task` task cancelled while it reads is closed in the call, as Lute's `task.cancel` closes its thread:
    /// the script cannot resume it (`coroutine.resume`) and have it take the chunk read for the next reader (it once
    /// did, while its cancel waited for the scheduler's next step).
    #[test]
    fn a_cancelled_reader_resumed_by_the_script_takes_no_chunk() {
        let (input, _asked) = fed();
        let input: &'static Input = Box::leak(Box::new(input));
        let lua = neoc_vm_core::make_engine().unwrap();
        let read =
            neoc_vm_core::lute::async_function(&lua, move |lua, _: mlua::MultiValue| read_from(lua, input))
                .unwrap();
        let arrive = lua
            .create_function(move |_, text: String| {
                input.arrive(Ok(Some(chunk(&text))));
                Ok(())
            })
            .unwrap();
        let spawn_task = lua
            .create_function(|lua, body: mlua::Function| {
                let task = neoc_vm_core::scheduler::spawn(lua, body, mlua::MultiValue::new())?;
                lua.create_function(move |_, ()| Ok(task.cancel()))
            })
            .unwrap();
        let spawn = lua
            .create_function(|lua, body: mlua::Function| {
                let thread = lua.create_thread(body)?;
                neoc_vm_core::scheduler::resume_now(lua, thread, mlua::MultiValue::new())
            })
            .unwrap();
        let globals = lua.globals();
        globals.set("read", read).unwrap();
        globals.set("arrive", arrive).unwrap();
        globals.set("spawn_task", spawn_task).unwrap();
        globals.set("spawn", spawn).unwrap();
        let main = lua
            .load(
                r#"
                log = {}
                local reader
                local cancel = spawn_task(function()
                    reader = coroutine.running()
                    table.insert(log, "cancelled " .. read())
                end)
                spawn(function() table.insert(log, "next " .. read()) end)
                assert(cancel())
                arrive("one")
                local ok, err = coroutine.resume(reader)
                table.insert(log, tostring(ok) .. " " .. tostring(err))
                "#,
            )
            .set_name("@main.luau")
            .into_function()
            .unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime
            .block_on(async {
                tokio::time::timeout(
                    std::time::Duration::from_secs(10),
                    neoc_vm_core::scheduler::Scheduler::run(&lua, main),
                )
                .await
            })
            .expect("the run ended")
            .unwrap();
        let log: Vec<String> = lua.load("return log").eval().unwrap();
        assert_eq!(log, ["false cannot resume dead coroutine", "next one"]);
    }

    /// A stream whose thread is gone refuses as libuv refuses a closed pipe: a read that cannot ask for a chunk, a
    /// write that cannot be queued, and a write the thread never answered.
    #[test]
    fn a_stream_whose_thread_is_gone_is_a_broken_pipe() {
        let (input, asked) = fed();
        drop(asked);
        assert!(matches!(input.read(), Err(LuteError::Plain(text)) if text == "broken pipe"));

        let (output, writes) = std::sync::mpsc::channel();
        drop(writes);
        assert!(
            matches!(queue_write(&output, b"lost".to_vec()), Err(LuteError::Plain(text)) if text == "broken pipe")
        );

        let (done, unanswered) = tokio::sync::oneshot::channel::<std::io::Result<()>>();
        drop(done);
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        assert!(
            matches!(runtime.block_on(answer(unanswered)), Err(LuteError::Plain(text)) if text == "broken pipe")
        );
    }

    /// Which part a child process of [`the_real_standard_streams_are_read_and_written`] plays: `streams`, both reads;
    /// `stalled`, the first read, then a wait that never ends, as a read whose wake was missed waits.
    const CHILD: &str = "NEOC_LUTE_IO_TEST_CHILD";

    /// How long a child process has to start (the process, its engine and its first read), and how long the test
    /// waits for the child once it has made that read (see [`run_child`]).
    const DEADLINE: std::time::Duration = std::time::Duration::from_secs(30);

    /// What a child writes for its first read, and for its second (the end of its input).
    const FIRST: &str = "read [a line\n]\n";
    const SECOND: &str = "then [end of file]\n";

    /// Runs this test binary again as a child playing `part` ([`CHILD`]), writes a line to its standard input and
    /// closes it, and reads what the child writes until it ends. The child has [`DEADLINE`] to start and make its
    /// first read (a busy machine may be slow to start a process, and that is not a missed wake); the `stall` that
    /// follows starts when the parent sees what that read gave, and a child that has not ended by then is killed and
    /// reaped. The error names the read it never made, with what it wrote: the test fails instead of waiting for
    /// ever on a child that missed a wake.
    fn run_child(part: &str, stall: std::time::Duration) -> Result<String, String> {
        use std::io::{Read as _, Write as _};
        use std::sync::mpsc::RecvTimeoutError;

        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::the_real_standard_streams_are_read_and_written", "--nocapture"])
            .args(["--test-threads", "1"])
            .env(CHILD, part)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(b"a line\n").unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let (wrote, written) = std::sync::mpsc::channel::<Vec<u8>>();
        // read on a thread of its own, so the wait for it can end at a deadline; it ends when the child does
        std::thread::spawn(move || {
            let mut chunk = [0; 256];
            while let Ok(n @ 1..) = stdout.read(&mut chunk) {
                let _ = wrote.send(chunk[..n].to_vec());
            }
        });
        let mut out = String::new();
        let mut bytes = Vec::new();
        let mut limit = DEADLINE;
        let mut until = std::time::Instant::now() + limit;
        let mut started = false;
        loop {
            match written.recv_timeout(until.saturating_duration_since(std::time::Instant::now())) {
                Ok(chunk) => {
                    bytes.extend(chunk);
                    out = String::from_utf8_lossy(&bytes).into_owned();
                    if !started && out.contains(FIRST) {
                        (started, limit) = (true, stall);
                        until = std::time::Instant::now() + limit;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    assert!(child.wait().unwrap().success(), "{out}");
                    return Ok(out);
                }
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        // what the child wrote before it was killed
        bytes.extend(written.iter().flatten());
        let out = String::from_utf8_lossy(&bytes).into_owned();
        Err(format!("the child had not ended after {limit:?}; it never made {}: {out:?}", missing(&out)))
    }

    /// The read a child's output `out` misses.
    fn missing(out: &str) -> &'static str {
        if !out.contains(FIRST) {
            "its first read (the line written to it)"
        } else if !out.contains(SECOND) {
            "its second read (the end of its input)"
        } else {
            "its end, after both reads"
        }
    }

    /// The real standard streams, in a child process (the test reads its own standard input nowhere else): the test
    /// runs itself again in the child (which [`child`] is when [`CHILD`] is set), writes a line to its standard input
    /// and closes it, and reads what the child wrote: the line one read gave, then `end of file`.
    #[test]
    fn the_real_standard_streams_are_read_and_written() {
        if let Some(part) = std::env::var_os(CHILD) {
            child(&part.to_string_lossy());
            return;
        }
        let out = run_child("streams", DEADLINE).unwrap_or_else(|error| panic!("{error}"));
        assert!(out.contains(FIRST), "{out}");
        assert!(out.contains(SECOND), "{out}");
    }

    /// A child that misses a read is killed and reaped when its stall deadline passes, and the failure names the read:
    /// the test of the real streams once read the child's output with no deadline, and waited for ever on a child that
    /// missed a wake. The stall is timed from the child's first read, not from the start of the process, so a slow
    /// start does not fail the test for the wrong reason.
    #[test]
    fn a_child_that_misses_a_read_is_killed_at_its_deadline() {
        let stall = std::time::Duration::from_secs(2);
        let error = run_child("stalled", stall).expect_err("the stalled child ended");
        assert!(error.contains(&format!("the child had not ended after {stall:?}")), "{error}");
        assert!(error.contains("it never made its second read (the end of its input)"), "{error}");
        assert!(error.contains(r"read [a line\n]"), "what it wrote is not in the failure: {error}");
        assert_eq!(missing(""), "its first read (the line written to it)");
        assert_eq!(missing(&format!("{FIRST}{SECOND}")), "its end, after both reads");
    }

    /// The child process of [`the_real_standard_streams_are_read_and_written`]: reads its standard input through
    /// `@lute/io` (twice, or once when `part` is `stalled`, which then waits until it is killed), and writes what each
    /// read gave.
    fn child(part: &str) {
        let lua = neoc_vm_core::make_engine().unwrap();
        lua.globals().set("io", open(&lua).unwrap()).unwrap();
        lua.globals().set("stalled", part == "stalled").unwrap();
        let main = lua
            .load(
                r#"
                local first = io.read()
                io.write("read [", first, "]\n")
                if stalled then
                    return
                end
                local ok, err = pcall(io.read)
                io.write("then [", tostring(err), "]\n")
                "#,
            )
            .set_name("@main.luau")
            .into_function()
            .unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(neoc_vm_core::scheduler::Scheduler::run(&lua, main)).unwrap();
        if part == "stalled" {
            std::thread::sleep(DEADLINE * 10);
        }
    }
}
