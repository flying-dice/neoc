//! neoc's own threads, lent to the async runtimes that native modules bring ([`neoc_abi::Threads`]).
//!
//! A module's runtime is as old as the process, and neoc's need not be: what a runtime that ends leaves is kept for the
//! next.

// the C side of what a module calls
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{c_int, c_void};
use std::os::fd::{BorrowedFd, RawFd};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use mlua::{LightUserData, Lua};
use neoc_abi::Threads;
use neoc_abi::threads::{Job, NEVER, Turn};
use parking_lot::Mutex;
use tokio::io::Interest;
use tokio::io::unix::AsyncFd;
use tokio::runtime::{Handle, RuntimeFlavor};

static LENT: Threads = Threads { ready, run, block, watch };

static LENDER: Lender = Lender::new();

#[derive(Debug)]
struct Lender {
    /// The runtime whose threads are lent; one is kept for each runtime there was.
    current: AtomicPtr<Handle>,
    /// What a runtime that ended had yet to do.
    left: Mutex<Vec<Left>>,
}

#[derive(Debug)]
enum Left {
    Job(Ready),
    Watch(Watched),
}

/// Publishes the threads to the native modules of this engine.
pub(crate) fn publish(lua: &Lua) -> mlua::Result<()> {
    if LENDER.current().is_some() {
        LENDER.attend();
    }
    lua.set_named_registry_value(neoc_abi::THREADS, LightUserData((&raw const LENT).cast_mut().cast()))
}

impl Lender {
    const fn new() -> Self {
        Self { current: AtomicPtr::new(std::ptr::null_mut()), left: Mutex::new(Vec::new()) }
    }

    fn current(&self) -> Option<&'static Handle> {
        // SAFETY: null, or a handle that was leaked.
        unsafe { self.current.load(Ordering::Acquire).as_ref() }
    }

    /// Lends the threads of the runtime this is called in, if it has more than one to it. Whether any are lent.
    fn attend(&'static self) -> bool {
        let Ok(here) = Handle::try_current() else { return self.current().is_some() };
        if here.runtime_flavor() != RuntimeFlavor::MultiThread {
            return self.current().is_some();
        }
        let left = {
            let mut left = self.left.lock();
            if self.current().is_none_or(|lent| lent.id() != here.id()) {
                self.current.store(Box::into_raw(Box::new(here)), Ordering::Release);
            }
            std::mem::take(&mut *left)
        };
        for left in left {
            match left {
                Left::Job(job) => self.queue(job, false),
                Left::Watch(watched) => drop(self.begin(watched)),
            }
        }
        true
    }

    fn queue(&'static self, job: Ready, yields: bool) {
        // a task of tokio's costs more to make than to run
        let idle = IDLE.try_with(|idle| idle.borrow_mut().pop()).ok().flatten();
        let Some(job) = (match idle {
            Some(runner) => runner.give(job, yields),
            None => Some(job),
        }) else {
            return;
        };
        let Some(runtime) = self.current() else { return };
        let runner = Arc::new(Runner { next: Mutex::new(Next::Job(job, yields)), waker: OnceLock::new() });
        drop(runtime.spawn(Running(runner)));
    }

    /// Watches it on the threads that are lent, or gives it back.
    fn begin(&'static self, mut watched: Watched) -> Result<(), Watched> {
        let (Some(runtime), Some((fd, ..))) = (self.current(), watched.what) else { return Err(watched) };
        let _in = runtime.enter();
        // SAFETY: a module never closes what it has watched.
        let fd = unsafe { BorrowedFd::borrow_raw(fd) };
        // SAFETY: the same descriptor for as long as it is watched.
        let watching = || unsafe { AsyncFd::register_with_interest(fd, Interest::READABLE) };
        // it panics in a runtime without I/O
        let Ok(Ok(fd)) = catch_unwind(AssertUnwindSafe(watching)) else {
            return Err(watched);
        };
        drop(runtime.spawn(async move {
            loop {
                let next = watched.turn();
                if next == 0 {
                    tokio::task::yield_now().await;
                    continue;
                }
                // what is ready is forgotten before the turn that takes it, so what comes during the turn is seen after it
                let ready = async {
                    match fd.readable().await {
                        Ok(mut ready) => ready.clear_ready(),
                        // the runtime ends, and this with it
                        Err(_) => std::future::pending().await,
                    }
                };
                if next == NEVER {
                    ready.await;
                } else {
                    let _due = tokio::time::timeout(Duration::from_nanos(next), ready).await;
                }
                // waiting for a descriptor that is always ready never gives the thread back by itself
                tokio::task::consume_budget().await;
            }
        }));
        Ok(())
    }
}

unsafe extern "C" fn ready() -> c_int {
    c_int::from(LENDER.attend())
}

unsafe extern "C" fn run(job: *mut c_void, run: Job, yields: c_int) {
    LENDER.queue(Ready { what: Some((job, run)), to: &LENDER }, yields != 0);
}

unsafe extern "C" fn block(job: *mut c_void, run: Job) {
    // SAFETY: as the module says.
    tokio::task::block_in_place(|| unsafe { run(job) });
}

unsafe extern "C" fn watch(fd: c_int, runtime: *mut c_void, turn: Turn) -> c_int {
    match LENDER.begin(Watched { what: Some((fd, runtime, turn)), to: &LENDER }) {
        Ok(()) => 1,
        Err(mut watched) => {
            watched.what = None;
            0
        }
    }
}

/// A task that runs a job each time it is woken, and is kept for the next by the thread it ran on.
struct Runner {
    next: Mutex<Next>,
    /// Its own, once it ran.
    waker: OnceLock<Waker>,
}

enum Next {
    Nothing,
    /// And whether what is ready already goes first.
    Job(Ready, bool),
    /// The runtime has let go of the task.
    Gone,
}

/// How many a thread keeps.
const KEPT: usize = 64;

thread_local! {
    static IDLE: RefCell<Vec<Arc<Runner>>> = const { RefCell::new(Vec::new()) };
}

impl Runner {
    /// Has the task run it, on the runtime it is of. Given back when that has ended.
    fn give(&self, job: Ready, yields: bool) -> Option<Ready> {
        {
            let mut next = self.next.lock();
            if matches!(*next, Next::Gone) {
                return Some(job);
            }
            *next = Next::Job(job, yields);
        }
        if let Some(waker) = self.waker.get() {
            waker.wake_by_ref();
        }
        None
    }
}

struct Running(Arc<Runner>);

impl Future for Running {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        self.0.waker.get_or_init(|| cx.waker().clone());
        let next = std::mem::replace(&mut *self.0.next.lock(), Next::Nothing);
        match next {
            Next::Job(job, true) => {
                *self.0.next.lock() = Next::Job(job, false);
                // a task that wakes itself goes after the others
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
            Next::Job(job, false) => job.go(),
            Next::Nothing | Next::Gone => return Poll::Pending,
        }
        // only this thread takes it from there, and not before this returns
        let kept = IDLE.try_with(|idle| {
            let mut idle = idle.borrow_mut();
            let room = idle.len() < KEPT;
            if room {
                idle.push(Arc::clone(&self.0));
            }
            room
        });
        if kept == Ok(true) { Poll::Pending } else { Poll::Ready(()) }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // what it had to do is left to the next runtime, once the lock is let go of
        let left = std::mem::replace(&mut *self.0.next.lock(), Next::Gone);
        drop(left);
    }
}

/// Something ready to go on, dropped only by a runtime that ends.
#[derive(Debug)]
struct Ready {
    what: Option<(*mut c_void, Job)>,
    to: &'static Lender,
}
// SAFETY: a module gives it to any thread.
unsafe impl Send for Ready {}

impl Ready {
    fn go(mut self) {
        if let Some((job, run)) = self.what.take() {
            // SAFETY: given to `run` with this function, and taken once.
            unsafe { run(job) }
        }
    }
}

impl Drop for Ready {
    fn drop(&mut self) {
        if let Some(what) = self.what.take() {
            self.to.left.lock().push(Left::Job(Self { what: Some(what), to: self.to }));
        }
    }
}

#[derive(Debug)]
struct Watched {
    what: Option<(RawFd, *mut c_void, Turn)>,
    to: &'static Lender,
}
// SAFETY: a module gives it to any thread, one at a time.
unsafe impl Send for Watched {}

impl Drop for Watched {
    fn drop(&mut self) {
        if let Some(what) = self.what.take() {
            self.to.left.lock().push(Left::Watch(Self { what: Some(what), to: self.to }));
        }
    }
}

impl Watched {
    fn turn(&mut self) -> u64 {
        let Some((_, runtime, turn)) = self.what else { return NEVER };
        // SAFETY: given to `watch` with this function; `&mut` keeps it to one call at a time.
        unsafe { turn(runtime) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Instant;

    const LONG: Duration = Duration::from_secs(10);

    fn lender() -> &'static Lender {
        Box::leak(Box::new(Lender::new()))
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap()
    }

    unsafe extern "C" fn tell(to: *mut c_void) {
        let to = unsafe { Box::from_raw(to.cast::<Sender<std::thread::ThreadId>>()) };
        let _gone = to.send(std::thread::current().id());
    }

    fn job(to: &'static Lender) -> (Ready, Receiver<std::thread::ThreadId>) {
        let (tell_it, told) = channel::<std::thread::ThreadId>();
        (Ready { what: Some((Box::into_raw(Box::new(tell_it)).cast(), tell)), to }, told)
    }

    /// A socket that is read to its end at each turn, which is due again after `due`.
    struct Socket {
        read: std::os::unix::net::UnixStream,
        turns: Sender<usize>,
        due: u64,
    }

    unsafe extern "C" fn turn(socket: *mut c_void) -> u64 {
        let socket = unsafe { &mut *socket.cast::<Socket>() };
        let mut all = Vec::new();
        let _would_block = socket.read.read_to_end(&mut all);
        let _gone = socket.turns.send(all.len());
        socket.due
    }

    fn socket(to: &'static Lender, due: u64) -> (Watched, std::os::unix::net::UnixStream, Receiver<usize>) {
        let (read, write) = std::os::unix::net::UnixStream::pair().unwrap();
        read.set_nonblocking(true).unwrap();
        let (turns, turned) = channel();
        let fd = read.as_raw_fd();
        let socket = Box::into_raw(Box::new(Socket { read, turns, due }));
        (Watched { what: Some((fd, socket.cast(), turn)), to }, write, turned)
    }

    #[test]
    fn a_job_is_run_by_a_thread_of_the_runtime_and_not_by_whoever_queues_it() {
        let (lender, runtime) = (lender(), runtime());
        assert!(!lender.attend(), "there is no runtime here");
        runtime.block_on(async { assert!(lender.attend()) });
        for yields in [false, true] {
            let (job, told) = job(lender);
            lender.queue(job, yields);
            assert_ne!(told.recv_timeout(LONG).unwrap(), std::thread::current().id());
        }
    }

    #[test]
    fn jobs_that_queue_jobs_are_each_run_once_whoever_queues_them() {
        struct Tree(usize, &'static Lender, Sender<()>);
        unsafe extern "C" fn grow(tree: *mut c_void) {
            let Tree(high, to, done) = *unsafe { Box::from_raw(tree.cast::<Tree>()) };
            if high > 0 {
                for _ in 0..2 {
                    plant(Tree(high - 1, to, done.clone()), high % 2 == 0);
                }
            }
            done.send(()).unwrap();
        }
        fn plant(tree: Tree, yields: bool) {
            let to = tree.1;
            to.queue(Ready { what: Some((Box::into_raw(Box::new(tree)).cast(), grow)), to }, yields);
        }
        let (lender, runtime) = (lender(), runtime());
        runtime.block_on(async { lender.attend() });
        let (done, all) = channel();
        for _ in 0..4 {
            plant(Tree(11, lender, done.clone()), false);
        }
        for _ in 0..4 * 4095 {
            all.recv_timeout(LONG).expect("no job is lost");
        }
        assert!(all.try_recv().is_err(), "nor run twice");
    }

    #[test]
    fn a_runtime_of_one_thread_lends_none() {
        let lender = lender();
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async { assert!(!lender.attend()) });
    }

    #[test]
    fn a_runtime_that_ends_leaves_its_jobs_and_what_it_watched_to_the_next() {
        let lender = lender();
        let first = runtime();
        first.block_on(async { lender.attend() });
        let (watched, mut write, turned) = socket(lender, NEVER);
        assert!(lender.begin(watched).is_ok());
        assert_eq!(turned.recv_timeout(LONG), Ok(0), "it is turned once to begin with");
        drop(first);
        let (job, told) = job(lender);
        lender.queue(job, false);
        assert!(told.try_recv().is_err());
        write.write_all(b"meanwhile").unwrap();

        let second = runtime();
        second.block_on(async { lender.attend() });
        told.recv_timeout(LONG).unwrap();
        assert_eq!(turned.recv_timeout(LONG), Ok(9));
        write.write_all(b"after").unwrap();
        assert_eq!(turned.iter().find(|read| *read > 0), Some(5));
    }

    #[test]
    fn it_is_turned_when_the_descriptor_is_readable_and_when_it_is_due() {
        let (lender, runtime) = (lender(), runtime());
        runtime.block_on(async { lender.attend() });
        let (watched, mut write, turned) = socket(lender, NEVER);
        assert!(lender.begin(watched).is_ok());
        assert_eq!(turned.recv_timeout(LONG), Ok(0));
        // each of many that come one after the other, some during a turn
        let mut sent = 0;
        for some in 1..=500 {
            write.write_all(&vec![0; some]).unwrap();
            sent += some;
        }
        while sent > 0 {
            sent -= turned.recv_timeout(LONG).expect("what was sent is seen");
        }
        let (watched, _write, turned) = socket(lender, 5_000_000);
        let began = Instant::now();
        assert!(lender.begin(watched).is_ok());
        for _ in 0..4 {
            turned.recv_timeout(LONG).unwrap();
        }
        assert!(began.elapsed() >= Duration::from_millis(15), "three waits of 5 ms");
    }

    #[test]
    fn a_descriptor_that_is_always_readable_does_not_keep_the_thread() {
        let lender = lender();
        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        runtime.block_on(async { lender.attend() });
        let (watched, write, turned) = socket(lender, NEVER);
        assert!(lender.begin(watched).is_ok());
        // the end of a stream is ready for good
        drop(write);
        for _ in 0..1000 {
            turned.recv_timeout(LONG).unwrap();
        }
        let (job, told) = job(lender);
        lender.queue(job, false);
        let ran = told.recv_timeout(LONG);
        // one that is kept would never end
        runtime.shutdown_background();
        ran.expect("the only thread runs something else too");
    }

    #[test]
    fn what_cannot_be_watched_is_given_back() {
        let lender = lender();
        let (mut watched, _write, _turned) = socket(lender, NEVER);
        watched = lender.begin(watched).expect_err("there is no runtime");
        let bare = tokio::runtime::Builder::new_multi_thread().worker_threads(1).build().unwrap();
        bare.block_on(async { lender.attend() });
        assert!(lender.begin(watched).is_err(), "a runtime without I/O");
    }
}
