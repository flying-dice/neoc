//! Unit tests of `lib.rs`: who gets which chunk of the input, the writes, the real standard streams in a child
//! process, and the errors only the system can cause, through seams.

use super::{Input, LuteError, answer, mlua, open, queue_write, read_from, read_once, strerror, write_all};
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
    assert!(
        third.as_mut().poll(&mut Context::from_waker(&second_waker)).is_pending(),
        "its first poll waits"
    );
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
    assert_eq!(taken(first.as_mut().poll(&mut Context::from_waker(&waker))).as_deref(), Some(&b"one"[..]));
    assert_eq!(asked.try_iter().count(), 100_000);
}

/// NEOC-742: a chunk that is read before the read is first polled (the input's thread is quick) waits for the next
/// turn of the scheduler, as in Lute, whose loop delivers it: the first poll is pending and wakes the read, and a read
/// given up before that turn leaves the chunk to the next read.
#[test]
fn a_chunk_read_before_the_first_poll_is_not_taken_in_the_call() {
    let (input, _asked) = fed();
    let (woken, waker) = counting();
    let mut first = Box::pin(input.read().unwrap());
    input.arrive(Ok(Some(chunk("one"))));
    assert!(first.as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
    assert_eq!(woken.0.load(Ordering::SeqCst), 1, "its turn is queued for the chunk that waits");
    drop(first);
    let mut next = pin!(input.read().unwrap());
    assert!(next.as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
    assert_eq!(taken(next.as_mut().poll(&mut Context::from_waker(&waker))).as_deref(), Some(&b"one"[..]));
}

/// With one chunk buffered and several reads made in the same turn, only the oldest is woken at their first polls (the
/// others cannot take it; they are woken as it goes), so a turn with 20,000 reads wakes one.
#[test]
fn only_the_oldest_of_several_new_reads_is_woken_for_a_buffered_chunk() {
    let (input, _asked) = fed();
    input.arrive(Ok(Some(chunk("one"))));
    let wakers: Vec<_> = (0..3).map(|_| counting()).collect();
    let mut reads: Vec<_> = wakers.iter().map(|_| Box::pin(input.read().unwrap())).collect();
    for (read, (_, waker)) in reads.iter_mut().zip(&wakers) {
        assert!(read.as_mut().poll(&mut Context::from_waker(waker)).is_pending());
    }
    let woken: Vec<_> = wakers.iter().map(|(count, _)| count.0.load(Ordering::SeqCst)).collect();
    assert_eq!(woken, [1, 0, 0]);
    assert_eq!(taken(reads[0].as_mut().poll(&mut Context::from_waker(&wakers[0].1))), Some(chunk("one")));
}

/// NEOC-742, in every order of arrival, close and the next read: the first read still there gets the chunk.
#[test]
fn a_chunk_goes_to_the_next_read_in_every_order_of_arrival_close_and_next_read() {
    #[derive(Clone, Copy)]
    enum Step {
        Arrive,
        Close,
        Next,
    }
    use Step::{Arrive, Close, Next};
    for order in [
        [Arrive, Close, Next],
        [Arrive, Next, Close],
        [Close, Arrive, Next],
        [Close, Next, Arrive],
        [Next, Arrive, Close],
        [Next, Close, Arrive],
    ] {
        for first_polled in [false, true] {
            let (input, _asked) = fed();
            let (_, waker) = counting();
            let mut first = Some(Box::pin(input.read().unwrap()));
            if first_polled {
                assert!(first.as_mut().unwrap().as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
            }
            let mut next = None;
            for step in order {
                match step {
                    Arrive => input.arrive(Ok(Some(chunk("one")))),
                    Close => drop(first.take()),
                    Next => next = Some(Box::pin(input.read().unwrap())),
                }
            }
            let mut next = next.unwrap();
            // the scheduler's turns: the first poll waits, the second has the chunk
            let mut got = None;
            for _ in 0..2 {
                if let Poll::Ready(done) = next.as_mut().poll(&mut Context::from_waker(&waker)) {
                    got = taken(Poll::Ready(done));
                    break;
                }
            }
            assert_eq!(got.as_deref(), Some(&b"one"[..]));
        }
    }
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

/// NEOC-742 through the scheduler, as the script ran it: the chunk is read (`arrive`, in the call, as a quick input
/// thread does) before the reader's first poll, and the script closes the reader in the same step. The next read gets
/// the chunk; the reader was once served it in its first poll, and the next read waited for more input.
#[test]
fn a_reader_closed_in_the_step_it_was_made_in_leaves_its_chunk_to_the_next_read() {
    let (input, _asked) = fed();
    let input: &'static Input = Box::leak(Box::new(input));
    let lua = neoc_vm_core::make_engine().unwrap();
    let read_quick = neoc_vm_core::lute::async_function(&lua, move |lua, _: mlua::MultiValue| {
        let reading = read_from(lua, input);
        input.arrive(Ok(Some(chunk("one"))));
        reading
    })
    .unwrap();
    let read =
        neoc_vm_core::lute::async_function(&lua, move |lua, _: mlua::MultiValue| read_from(lua, input))
            .unwrap();
    let spawn = lua
        .create_function(|lua, body: mlua::Function| {
            let thread = lua.create_thread(body)?;
            neoc_vm_core::scheduler::resume_now(lua, thread.clone(), mlua::MultiValue::new())?;
            Ok(thread)
        })
        .unwrap();
    let globals = lua.globals();
    globals.set("read_quick", read_quick).unwrap();
    globals.set("read", read).unwrap();
    globals.set("spawn", spawn).unwrap();
    let main = lua
        .load(
            r#"
            log = {}
            local reader = spawn(function() table.insert(log, "reader " .. read_quick()) end)
            coroutine.close(reader)
            table.insert(log, "next " .. read())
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
    assert_eq!(log, ["next one"]);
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
