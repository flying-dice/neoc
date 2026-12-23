//! The scheduler behind `@neoc/task` and `@lute/task`: Lute's run loop (`lute/runtime/src/runtime.cpp`), on tokio.
//!
//! Lute keeps one FIFO of threads that are ready to run (`runningThreads`) and loops: it lets the event loop run, takes
//! in what finished meanwhile (each finished timer or native call puts its thread at the back of the FIFO), then
//! resumes **one** thread from the front until it yields. Here it is the same, with tokio in libuv's place:
//!
//! - **The FIFO** is [`State::ready`]. `task.defer` puts a thread at its back; `task.spawn` resumes one inside the
//!   call instead (until its first yield), as Lute does.
//! - **A thread that waits** in an async host function (`task.wait`, a file read, any `@neoc/*` call that waits) is
//!   *parked*, one entry per thread: its future holds a waker of the scheduler's ([`ThreadWaker`]), and when the
//!   future can go on the waker records a continuation; the next step puts the thread at the back of the FIFO and, in
//!   its turn, resumes it, which polls the future to its end inside the thread. A thread parked again (resumed by
//!   something else meanwhile: `task.resume`, `coroutine.resume`) replaces its entry, and a wake for the entry it
//!   replaced is passed over.
//! - **Timers** are the scheduler's own, one ordered queue as libuv's: `@neoc/task`'s `delay` parks its new thread on
//!   one, each `@lute/task.delay` is a timer that queues its thread when it fires (two delays of a thread resume it
//!   twice, as Lute's two timers do), and `@lute/task.wait` and `@neoc/task`'s `wait` wait on one ([`sleep`]). Each
//!   step first fires the timers that are due, in the order of their deadlines and then of their making, so a
//!   `task.delay(0, f)` made before a `task.wait()` runs `f` first. A wait in a thread the embedder resumes itself (a
//!   `NeoCloud` handler) is a place in the FIFO once its timer fires ([`Turn::Host`]): the embedder is woken when that
//!   place's turn comes, behind every thread queued before it, as in Lute, where every thread runs on the one
//!   scheduler.
//! - **A wait that cannot yield** (inside a `table.sort` comparator or a metamethod) fails as Lute's does ("attempt to
//!   yield across metamethod/C-call boundary"), and its call is let go of at once ([`refused`]): it leaves no timer to
//!   keep a run going, nor an entry to resume its thread later where it stopped for other reasons.
//! - **A step** ([`step`]) fires the timers due, takes in every continuation, then resumes the thread at the front,
//!   and runs while the VM is locked, so nothing the script does can come between a check and a resume (a task
//!   cancelled by the script in the same breath as its time came never runs).
//! - **A run** ([`Scheduler::run`], what `neoc run` does) puts the main chunk in the FIFO and steps until no work is
//!   left: nothing ready, nothing parked, no timer, no live handle ([`Hold`]: an `@lute/fs` watcher). An engine an
//!   embedder drives itself (`exec_async`, as `NeoCloud` and the tests do) gets a loop of its own, started with its
//!   first thread and stopped with its [`Life`]: the script's own code runs where the embedder drives it, its threads
//!   here. One thing drives an engine's threads at a time ([`Driver`]), and only while it runs: once a run has ended,
//!   or the embedder has stopped the loop ([`Scheduler::wait_all`]), the next thread that waits starts a loop again. A
//!   run started while the embedder's loop drives steps the one FIFO beside it; every wake reaches both, and each
//!   listens before it looks for work, so neither sleeps through work the other finished. A run lets go of its driver
//!   under the same lock as its last look for work.
//! - **One tokio runtime per VM** is an embedder rule (decided 2026-12-07), documented, not checked: drive each VM
//!   from one runtime at a time. A second runtime driving the same VM is unsupported and may hang (a loop started on a
//!   runtime the embedder leaves idle, once its `block_on` has returned, is never polled again, and a wait from
//!   another runtime waits on it). Runtimes used one after another work only once the VM is drained (no task, timer,
//!   watcher or server left): a dropped runtime drops its loop, and the next wait starts another. Work a dropped
//!   runtime leaves behind is unsupported: what the scheduler holds may stay queued and run under the next runtime,
//!   while what the old runtime held (a parked `@neoc/time.sleep`'s timer) fails when resumed.
//! - **The loop's step function is made when the scheduler is installed** ([`install_step`]): a loop that starts later
//!   allocates nothing in the engine, so starting one cannot fail, and a driver is never published for a loop that
//!   would not start.
//!
//! A thread a script closes (`coroutine.close`), or a `@neoc/task` task it cancels, leaves the scheduler and lets go of
//! what it waited on at once, whether it was parked or a wake had queued it: the in-flight host call's future is
//! dropped ([`Release`]: a child process is killed, a request closed, a timer removed), its places in the FIFO and its
//! delayed resumes are dropped, and the module top levels it was running are given up (`package`'s `abandon`). A
//! `@neoc/task` task stays that task wherever its thread is (queued, parked, or resumed by the script itself), so closing
//! its thread ends it as cancelled and cancelling it closes its thread, whatever entry came first: at once, in the
//! call, as Lute's `task.cancel` is `coroutine.close`, unless the thread is running (it cancelled itself), when it is
//! closed once it stops. A thread resumes in the tracing span it was started in.
//!
//! A host function that panics inside a thread fails that thread like an error does (see [`crate::panics`]). A task
//! that fails while nothing is waiting for it is said when it fails: where the engine's log lines go, when the
//! embedder took them ([`crate::log_sink`]), else on stderr at the end of the step it failed in, unless something has
//! awaited it by then.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use futures::Stream as _;
use mlua::thread::ThreadStatus;
use mlua::{Function, Lua, MultiValue, Thread, Value};
use parking_lot::Mutex;
use tokio::sync::Notify;
use tokio::time::Instant;

use crate::lifecycle::{Life, Pruned};
use crate::log_sink::{LogFn, log_sink};
use crate::panics;

/// How a task ended.
#[derive(Clone, Debug)]
pub enum Outcome {
    /// It returned these values.
    Returned(Vec<Value>),
    /// It raised this error, or a host function it called panicked.
    Failed(String),
    /// It was cancelled before it ended.
    Cancelled,
}

/// The state a [`TaskHandle`] shares with the scheduler that runs the task's thread.
struct TaskInner {
    outcome: Mutex<Option<Outcome>>,
    notify: Notify,
    awaited: AtomicBool,
    /// Where the engine's log lines go, if the embedder took them: a failure nothing waits for is said there.
    sink: Option<LogFn>,
    /// The failure was said already: [`Scheduler::wait_all`] does not say it again.
    reported: AtomicBool,
    /// The scheduler the task runs on and its thread's key there: a cancellation tells it to let the thread go.
    entry: Mutex<Option<(Weak<Shared>, Key)>>,
}

impl TaskInner {
    fn new(sink: Option<LogFn>) -> Self {
        Self {
            outcome: Mutex::new(None),
            notify: Notify::new(),
            awaited: AtomicBool::new(false),
            sink,
            reported: AtomicBool::new(false),
            entry: Mutex::new(None),
        }
    }

    /// Record how the task ended, unless it already has an outcome (it was cancelled first). A failure nothing awaits
    /// is said: at once where the embedder takes the engine's log lines, else on stderr once the step is over, if
    /// nothing has awaited it by then (a script that spawns a task and awaits it at once handles its failure). A
    /// failure said counts for the run's exit status ([`Scheduler::had_task_errors`]), even if the script awaits the
    /// task later.
    fn complete(self: &Arc<Self>, shared: &Shared, outcome: Outcome) {
        let mut guard = self.outcome.lock();
        if guard.is_some() {
            return;
        }
        let failed = match &outcome {
            Outcome::Failed(error) if !self.awaited.load(Ordering::Relaxed) => Some(error.clone()),
            _ => None,
        };
        if let (Some(error), Some(sink)) = (&failed, &self.sink) {
            self.reported.store(true, Ordering::Relaxed);
            shared.had_errors.store(true, Ordering::Relaxed);
            sink("error", &failed_task_line(error));
        }
        *guard = Some(outcome);
        drop(guard);
        self.notify.notify_waiters();
        if let (Some(error), None) = (failed, &self.sink) {
            shared.push(Continuation::Report(self.clone(), error));
        }
    }

    /// Say the failure `error` on stderr, unless something awaited the task or it was said already; it counts for the
    /// run's exit status.
    fn report_unawaited(&self, shared: &Shared, error: &str) {
        if self.awaited.load(Ordering::Relaxed) || self.reported.swap(true, Ordering::Relaxed) {
            return;
        }
        shared.had_errors.store(true, Ordering::Relaxed);
        eprintln!("error in un-awaited task: {error}");
    }

    /// Whether this call was the one that cancelled the task. Its thread is let go of as [`Shared::cancel`] says.
    fn cancel(&self) -> bool {
        let mut guard = self.outcome.lock();
        if guard.is_some() {
            return false;
        }
        *guard = Some(Outcome::Cancelled);
        drop(guard);
        self.notify.notify_waiters();
        let entry = self.entry.lock().clone();
        if let Some((shared, key)) = entry
            && let Some(shared) = shared.upgrade()
        {
            shared.cancel(key);
        }
        true
    }

    fn is_finished(&self) -> bool {
        self.outcome.lock().is_some()
    }

    /// The error of a task that failed and that nobody has awaited, and whether it was said already.
    fn unobserved_error(&self) -> Option<(String, bool)> {
        if self.awaited.load(Ordering::Relaxed) {
            return None;
        }
        match &*self.outcome.lock() {
            Some(Outcome::Failed(error)) => Some((error.clone(), self.reported.load(Ordering::Relaxed))),
            _ => None,
        }
    }
}

/// The log line of a thread that failed while nothing waited for it, as `@neoc/log` writes one (JSON: `level`, `msg`,
/// then the fields).
fn failed_task_line(error: &str) -> String {
    let error = error
        .split_once(
            "
stack traceback:",
        )
        .map_or(error, |(message, _)| message)
        .trim();
    serde_json::json!({ "level": "error", "msg": "a background task failed", "error": error }).to_string()
}

/// A task a script started with `@neoc/task`. Clones are the same task.
#[derive(Clone)]
pub struct TaskHandle {
    inner: Arc<TaskInner>,
}

impl TaskHandle {
    /// Cancel the task. `true` when this call cancelled it, `false` when it had already ended.
    #[must_use = "whether the task was still running"]
    pub fn cancel(&self) -> bool {
        self.inner.cancel()
    }

    /// Whether the task has ended: it returned, failed or was cancelled.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.inner.is_finished()
    }

    /// Wait for the task to end; how it ended. Asking is what marks a failure as seen
    /// ([`Scheduler::wait_all`] reports the others). A task that has ended answers at once, every time.
    pub async fn outcome(&self) -> Outcome {
        self.inner.awaited.store(true, Ordering::Relaxed);
        loop {
            // the listener is enabled before the outcome is read, so an outcome set between the two is not missed
            let notified = self.inner.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if let Some(outcome) = self.inner.outcome.lock().clone() {
                return outcome;
            }
            notified.await;
        }
    }
}

/// What names a thread to the scheduler: the address of its Luau state. A thread the scheduler knows of is held by it
/// (a [`Thread`] is a reference), so the address is not reused meanwhile.
type Key = usize;

/// The key of `thread`. It locks the engine (mlua reads the address in the VM), so it is never called with the state
/// locked (see [`Shared::state`]).
fn key(thread: &Thread) -> Key {
    thread.to_pointer() as Key
}

/// What a thread of the scheduler's is to it.
#[derive(Clone)]
enum Kind {
    /// The main chunk of a [`Scheduler::run`].
    Main,
    /// A `@neoc/task` task: how it ends goes to its handle.
    Task(Arc<TaskInner>),
    /// A thread of `@lute/task` (or a callback a native module scheduled): its failure is reported, as Lute's are.
    Lute,
}

/// A thread the scheduler runs, its key, and the tracing span it was started in, which each of its resumes enters.
#[derive(Clone)]
struct Managed {
    thread: Thread,
    /// The thread's key, taken once when the record is made: the queue and the timers find a thread's entries by it
    /// with the state locked, where the engine is never entered (see [`Shared::state`]).
    key: Key,
    kind: Kind,
    span: tracing::Span,
}

impl Managed {
    /// A record of `thread`. It reads the thread's key in the engine: never made with the state locked.
    fn new(thread: Thread, kind: Kind) -> Self {
        let key = key(&thread);
        Self::keyed(thread, key, kind)
    }

    /// A record of `thread`, whose key is `key`: made without entering the engine.
    fn keyed(thread: Thread, key: Key, kind: Kind) -> Self {
        Self { thread, key, kind, span: tracing::Span::current() }
    }

    fn key(&self) -> Key {
        self.key
    }

    fn cancelled(&self) -> bool {
        matches!(&self.kind, Kind::Task(task) if task.is_finished())
    }
}

/// A thread in the FIFO, and what it is resumed with.
struct Ready {
    managed: Managed,
    args: MultiValue,
    /// The host call it waits in, when a wake queued it: a wake means its future can be polled again, not that it has
    /// ended, so the call is let go of if the thread leaves the scheduler before its turn.
    release: Option<Arc<dyn Release>>,
}

impl Ready {
    fn new(managed: Managed, args: MultiValue) -> Self {
        Self { managed, args, release: None }
    }

    /// Let go of the call it waits in, if any: it leaves the scheduler without running.
    fn release(self) {
        if let Some(call) = self.release {
            call.release();
        }
    }
}

/// What lets go of the work an in-flight host call waits on: dropping its future (a child process is killed, a socket
/// closed, a timer removed). Called on the VM's thread, without the scheduler's state locked.
pub(crate) trait Release: Send + Sync {
    fn release(&self);
}

/// A thread that waits, and the generation of the waker its wait was given.
struct Parked {
    managed: Managed,
    generation: u64,
    wait: Waiting,
}

/// What a parked thread waits for.
enum Waiting {
    /// An async host function: the call in flight, to let go of if the thread leaves the scheduler.
    Native(Option<Arc<dyn Release>>),
    /// Its timer (`delay`, the key of the timer), then to be resumed with these arguments.
    Timer { at: TimerKey, args: MultiValue },
}

/// A timer's place in the queue: its deadline, then the order it was made in.
type TimerKey = (Instant, u64);

/// What a timer does when it is due.
enum Timer {
    /// Queue the thread parked on it with this generation (`@neoc/task`'s `delay`).
    Thread { key: Key, generation: u64 },
    /// Queue this thread with these arguments, whatever it waits on meanwhile (`@lute/task`'s `delay`): each delay of a
    /// thread is a resume of its own, as each of Lute's is a libuv timer of its own.
    Resume(Ready),
    /// Wake a [`sleep`] of a thread the scheduler resumes: its waker queues the thread.
    Waker(Waker),
    /// End a [`sleep`] of a thread the embedder resumes itself, in its turn: the wait takes a place at the back of the
    /// FIFO ([`Turn::Host`]), and this waker, the embedder's, is woken when that place's turn comes.
    Host(Waker),
}

impl Timer {
    /// The resume of a `@lute/task` delay.
    fn into_resume(self) -> Option<Ready> {
        let Self::Resume(ready) = self else { return None };
        Some(ready)
    }
}

/// What builds a callback's arguments once its turn comes (the VM is needed to make Lua values).
type ArgsFn = Box<dyn FnOnce(&Lua) -> mlua::Result<MultiValue> + Send>;

/// Something that happened outside the VM and that the next step takes in (Lute's continuations).
enum Continuation {
    /// A parked thread can go on: the future it waits on was woken, or its timer fired. The generation names the
    /// entry the wake or the timer was for (a thread parked again has another).
    Due { key: Key, generation: u64 },
    /// A delayed resume's time came (`@lute/task`'s `delay`).
    Resume(Ready),
    /// The timer of a wait in a thread the embedder resumes fired: the wait takes its place in the FIFO.
    Host(TimerKey),
    /// A task was cancelled: its thread is let go.
    Cancelled { key: Key },
    /// A native module calls the callback of a [`Hold`] on a thread of its own (Lute's `scheduleLuauCallback`).
    Callback { hold: u64, args: ArgsFn },
    /// A task failed while nothing awaited it, with this error: said now, unless something awaited it meanwhile.
    Report(Arc<TaskInner>, String),
}

/// How the main chunk of a [`Scheduler::run`] stands.
enum Main {
    Running,
    Returned,
    Failed(mlua::Error),
}

/// The fewest gaps [`ReadyQueue`] closes up at once: below it, the gaps are left for their turns to pass them over.
const MIN_COMPACT: usize = 64;

/// A place in the FIFO.
enum Turn {
    /// A thread to resume.
    Thread(Ready),
    /// The end of a wait in a thread the embedder resumes itself, whose timer has fired ([`State::turns`]): its turn
    /// wakes the embedder, which resumes the thread.
    Host(TimerKey),
}

impl Turn {
    fn into_thread(self) -> Option<Ready> {
        let Self::Thread(ready) = self else { return None };
        Some(ready)
    }
}

/// The FIFO of threads ready to run. A thread the scheduler lets go of before its turn has its entries taken out by
/// the thread, without a walk over the queue: each leaves a gap in its place, passed over when its turn comes. Once
/// the gaps are half the queue (and at least [`MIN_COMPACT`]), they are closed up in one pass, the order kept, so the
/// queue holds at most about twice its live entries: a script that defers threads and closes them without ever
/// yielding (no turn ever comes to pass a gap over) does not grow it, and a turn does not walk past a pile of gaps.
#[derive(Default)]
struct ReadyQueue {
    /// The entries in their order; `None` where one was taken out.
    slots: VecDeque<Option<Turn>>,
    /// The place of `slots[0]` in the order of every entry queued since the queue was last closed up.
    first: usize,
    /// The places of each thread's entries still queued, oldest first.
    places: HashMap<Key, VecDeque<usize>>,
    /// The number of gaps in `slots`.
    gaps: usize,
    /// The number of [`Turn::Host`] entries in `slots`.
    hosts: usize,
}

impl ReadyQueue {
    fn push_back(&mut self, ready: Ready) {
        let place = self.first + self.slots.len();
        self.places.entry(ready.managed.key()).or_default().push_back(place);
        self.slots.push_back(Some(Turn::Thread(ready)));
    }

    /// Queue the end of an embedder's wait, whose timer is `at`.
    fn push_host(&mut self, at: TimerKey) {
        self.hosts += 1;
        self.slots.push_back(Some(Turn::Host(at)));
    }

    fn pop_front(&mut self) -> Option<Turn> {
        while let Some(slot) = self.slots.pop_front() {
            self.first += 1;
            let ready = match slot {
                None => {
                    self.gaps -= 1;
                    continue;
                }
                Some(Turn::Host(at)) => {
                    self.hosts -= 1;
                    return Some(Turn::Host(at));
                }
                Some(Turn::Thread(ready)) => ready,
            };
            // the oldest entry queued is its thread's oldest, the first of its places
            let key = ready.managed.key();
            let places = self.places.entry(key).or_default();
            places.pop_front();
            if places.is_empty() {
                self.places.remove(&key);
            }
            return Some(Turn::Thread(ready));
        }
        None
    }

    /// Take out every entry of a thread's, in their order.
    fn take(&mut self, key: Key) -> Vec<Ready> {
        let Some(places) = self.places.remove(&key) else {
            return Vec::new();
        };
        // each place is one of the thread's entries
        let taken: Vec<Ready> = places
            .into_iter()
            .filter_map(|place| self.slots.get_mut(place - self.first)?.take()?.into_thread())
            .collect();
        self.gaps += taken.len();
        if self.gaps >= MIN_COMPACT && 2 * self.gaps >= self.slots.len() {
            self.compact();
        }
        taken
    }

    /// Close up the gaps, in one pass, keeping the order: the places are counted afresh from the front.
    fn compact(&mut self) {
        self.slots.retain(Option::is_some);
        self.first = 0;
        self.gaps = 0;
        self.places.clear();
        for (place, turn) in self.slots.iter().flatten().enumerate() {
            if let Turn::Thread(ready) = turn {
                self.places.entry(ready.managed.key()).or_default().push_back(place);
            }
        }
    }

    /// Whether the thread has an entry queued.
    fn contains(&self, key: Key) -> bool {
        self.places.contains_key(&key)
    }

    fn is_empty(&self) -> bool {
        self.places.is_empty() && self.hosts == 0
    }
}

/// The timers, in the order they fire (their deadlines, then the order they were made in, as libuv's), and the
/// `@lute/task` delays of each thread, so a thread let go of drops its own without a walk over every timer.
#[derive(Default)]
struct Timers {
    queue: BTreeMap<TimerKey, Timer>,
    resumes: HashMap<Key, BTreeSet<TimerKey>>,
}

impl Timers {
    fn insert(&mut self, at: TimerKey, timer: Timer) {
        if let Timer::Resume(ready) = &timer {
            self.resumes.entry(ready.managed.key()).or_default().insert(at);
        }
        self.queue.insert(at, timer);
    }

    fn remove(&mut self, at: &TimerKey) -> Option<Timer> {
        let timer = self.queue.remove(at)?;
        self.unindex(&timer, at);
        Some(timer)
    }

    fn get_mut(&mut self, at: &TimerKey) -> Option<&mut Timer> {
        self.queue.get_mut(at)
    }

    /// The first timer, if it is due by `now`, and its key.
    fn pop_due(&mut self, now: Instant) -> Option<(TimerKey, Timer)> {
        let entry = self.queue.first_entry()?;
        if entry.key().0 > now {
            return None;
        }
        let (at, timer) = entry.remove_entry();
        self.unindex(&timer, &at);
        Some((at, timer))
    }

    /// Take out a thread's delayed resumes, in the order of their deadlines.
    fn take_resumes(&mut self, key: Key) -> Vec<Ready> {
        let Some(delays) = self.resumes.remove(&key) else {
            return Vec::new();
        };
        // each is a resume's timer still in the queue
        delays.into_iter().filter_map(|at| self.queue.remove(&at)?.into_resume()).collect()
    }

    fn next_deadline(&self) -> Option<Instant> {
        self.queue.keys().next().map(|(at, _)| *at)
    }

    fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    fn unindex(&mut self, timer: &Timer, at: &TimerKey) {
        let Timer::Resume(ready) = timer else { return };
        // a resume's timer is in its thread's set
        let key = ready.managed.key();
        let delays = self.resumes.entry(key).or_default();
        delays.remove(at);
        if delays.is_empty() {
            self.resumes.remove(&key);
        }
    }
}

#[derive(Default)]
struct State {
    next_id: u64,
    next_generation: u64,
    /// Lute's `runningThreads`.
    ready: ReadyQueue,
    continuations: Vec<Continuation>,
    /// The threads that wait, one entry per thread.
    parked: HashMap<Key, Parked>,
    /// The `@neoc/task` tasks whose threads have not ended or been let go, by thread: a task keeps what it is wherever
    /// its thread is (queued, or resumed by the script itself), not only while it is parked or running.
    task_threads: HashMap<Key, Managed>,
    /// The timers, in the order they fire.
    timers: Timers,
    /// The waits of threads the embedder resumes whose timers have fired and whose turns have not come yet, with the
    /// embedder's wakers: such a wait stays pending until its turn.
    turns: HashMap<TimerKey, Waker>,
    /// The threads being resumed by the scheduler now, innermost last (`spawn` resumes inside a resume).
    stepping: Vec<Managed>,
    /// Live handles: work that may schedule a thread later (a watcher).
    holds: usize,
    /// The callbacks of the live handles, by the handle's id: a callback stays in the VM's threads (a Lua value is
    /// never dropped on a thread of a native module's, where it would wait for the VM).
    callbacks: HashMap<u64, Function>,
    /// What drives these threads now, if anything: a [`Scheduler::run`], or the loop of an engine the embedder drives.
    driver: Option<Driver>,
    main: Option<Main>,
}

/// What drives an engine's threads, with an id of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Driver {
    /// A [`Scheduler::run`].
    Run(u64),
    /// The loop of an engine the embedder drives ([`drive`]).
    Loop(u64),
}

/// A driver's hold on the engine's threads, let go of when the driver ends however it ends (a run returns, fails or
/// is dropped; a loop ends, or its task is aborted or dropped with its runtime), so the next thread that waits starts
/// a loop ([`ensure_driven`]). A hold that is no longer the driver (the embedder stopped its loop and another started)
/// changes nothing.
struct Driving {
    shared: Weak<Shared>,
    driver: Driver,
}

impl Drop for Driving {
    fn drop(&mut self) {
        if let Some(shared) = self.shared.upgrade() {
            let mut state = shared.state.lock();
            if state.driver == Some(self.driver) {
                state.driver = None;
            }
        }
    }
}

impl State {
    fn next_generation(&mut self) -> u64 {
        self.next_generation += 1;
        self.next_generation
    }

    /// The scheduler's record of the thread whose key is `key`: the one it is resuming now, the one parked, or its
    /// task's; `None` for a thread it does not know.
    fn managed(&self, key: Key) -> Option<Managed> {
        self.stepping
            .last()
            .filter(|stepped| stepped.key() == key)
            .or_else(|| self.parked.get(&key).map(|parked| &parked.managed))
            .or_else(|| self.task_threads.get(&key))
            .cloned()
    }

    /// Park a thread, replacing what it waited on before (a thread waits on one thing). What the entry it replaces
    /// held is given back, to be let go of without the state locked.
    fn park(&mut self, parked: Parked) -> Option<Parked> {
        let old = self.unpark(parked.managed.key());
        self.parked.insert(parked.managed.key(), parked);
        old
    }

    /// Take a thread's entry out if it is still the one of `generation` (a wake or a timer for an entry the thread
    /// has left or replaced is passed over).
    fn take_parked(&mut self, key: Key, generation: u64) -> Option<Parked> {
        let current = self.parked.get(&key).is_some_and(|parked| parked.generation == generation);
        current.then(|| self.parked.remove(&key)).flatten()
    }

    /// Take a thread's entry out (it is resumed, closed or cancelled), with its timer.
    fn unpark(&mut self, key: Key) -> Option<Parked> {
        let old = self.parked.remove(&key);
        if let Some(Parked { wait: Waiting::Timer { at, .. }, .. }) = &old {
            self.timers.remove(at);
        }
        old
    }

    /// Take out what would resume a thread the scheduler lets go of: its places in the FIFO and its delayed resumes,
    /// found by the thread, without a walk over the others'.
    fn take_resumes(&mut self, key: Key) -> Vec<Ready> {
        let mut taken = self.ready.take(key);
        taken.extend(self.timers.take_resumes(key));
        taken
    }

    fn has_work(&self) -> bool {
        !self.ready.is_empty()
            || !self.continuations.is_empty()
            || !self.parked.is_empty()
            || !self.timers.is_empty()
            || self.holds > 0
    }

    /// Add a timer that does `what` once `after` has passed; its key.
    fn add_timer(&mut self, after: Duration, what: Timer) -> TimerKey {
        self.next_id += 1;
        let at = (Instant::now() + after, self.next_id);
        self.timers.insert(at, what);
        at
    }
}

/// Let go of what a parked thread waited on: its in-flight call, or nothing (its timer is out of the queue already).
fn release(parked: Option<Parked>) {
    if let Some(Parked { wait: Waiting::Native(Some(call)), .. }) = parked {
        call.release();
    }
}

/// Tests only: what [`Shared::reserved`] runs.
#[cfg(test)]
type Reserved = Box<dyn FnOnce(&Shared) + Send>;

/// What the scheduler of an engine shares with the wakers, timers and handles that outlive a call.
struct Shared {
    /// The scheduler's state. **Lock order: the engine, then the state.** The engine's lock (mlua's VM mutex) may be
    /// held when the state is locked (a step, and every host function, runs with it), but nothing done with the state
    /// locked enters the engine: no [`key`] (a thread's address is read in the VM; a [`Managed`] keeps its own), no
    /// thread status, resume or Lua call, and no drop of what may hold the last reference to a Lua value (mlua's drop
    /// of a last reference locks the engine), which is taken out and dropped once the state is let go of. Otherwise
    /// an OS thread that holds the state and waits for the engine (a [`TaskHandle::cancel`] off the VM's thread,
    /// letting a thread go) and the VM's thread, holding the engine and waiting for the state (`task.defer`), would
    /// wait for each other for ever.
    state: Mutex<State>,
    /// Told whenever a continuation arrives, a thread is queued or a timer is added.
    wake: Notify,
    life: Life,
    /// The loop of an engine the embedder drives: what [`Scheduler::wait_all`] aborts.
    handles: Mutex<Pruned<tokio::task::AbortHandle>>,
    /// `@neoc/task` tasks that are running, or that failed and nobody has awaited yet.
    tasks: Mutex<Pruned<Arc<TaskInner>>>,
    /// A thread failed and nothing was waiting for it.
    had_errors: AtomicBool,
    /// The function that runs one step with the VM locked.
    step: OnceLock<Function>,
    /// Luau's own `coroutine.close`, which the scheduler closes a thread with.
    close: OnceLock<Function>,
    /// The engine, for a cancellation that lets go of a task's thread in the call ([`Shared::cancel`]).
    lua: OnceLock<mlua::WeakLua>,
    /// Tests only: told each time the run has found work left and its wait for its next event has polled `Pending`
    /// ([`told_when_pending`]).
    #[cfg(test)]
    idle: Mutex<Option<std::sync::mpsc::Sender<()>>>,
    /// Tests only: run once by [`ensure_driven`] between publishing a loop's reservation and keeping its abort handle.
    #[cfg(test)]
    reserved: Mutex<Option<Reserved>>,
    /// Tests only: each driver that went on to a step of a loop ([`drive`]).
    #[cfg(test)]
    stepped: Mutex<Vec<Driver>>,
    /// Tests only: run once by a run between its last look for work and the release of its driver.
    #[cfg(test)]
    before_release: Mutex<Option<Reserved>>,
}

impl Shared {
    /// Wake every driver waiting for its next event: an embedder's loop and a run can drive one VM at once (a run
    /// started while the loop drives), and a wake given to one alone could leave the other asleep while the work it
    /// waits on (the main chunk, the last task) ends under the other. A driver listens before it looks for work
    /// ([`next_event`]), so a wake that comes while it is not waiting is not lost.
    fn wake_all(&self) {
        self.wake.notify_waiters();
    }

    fn push(&self, continuation: Continuation) {
        self.state.lock().continuations.push(continuation);
        self.wake_all();
    }

    /// A task was cancelled: its thread is let go of at once, as Lute's `task.cancel` closes it (`coroutine.close`),
    /// when it is suspended (wherever it is: parked, queued, delayed, or where the script resumed it itself) or has
    /// ended, so the script cannot resume it again (`coroutine.resume`) and have it run on. A thread that is running (a
    /// task cancelling itself, or a coroutine it resumed doing it) cannot be closed: it is let go of at the scheduler's
    /// next step, once it has stopped, and a resume by the scheduler meanwhile closes it instead. Called on another OS
    /// thread than the one the script runs on, this waits for the engine to be free.
    fn cancel(&self, key: Key) {
        let lua = self.lua.get().and_then(mlua::WeakLua::try_upgrade);
        let thread = self.state.lock().task_threads.get(&key).map(|task| task.thread.clone());
        match (lua, thread) {
            (Some(lua), Some(thread))
                if !matches!(thread.status(), ThreadStatus::Running | ThreadStatus::Normal) =>
            {
                let_go(&lua, self, &thread);
                // a run waiting for its next event (the deadline of the timer just taken out, or none) looks again
                // for work left, as it does when a continuation arrives
                self.wake_all();
            }
            _ => self.push(Continuation::Cancelled { key }),
        }
    }

    /// A task's thread has ended or been let go: its record goes (dropped without the state locked).
    fn task_gone(&self, key: Key) {
        let record = self.state.lock().task_threads.remove(&key);
        drop(record);
    }

    fn new_id(&self) -> u64 {
        let mut state = self.state.lock();
        state.next_id += 1;
        state.next_id
    }

    fn queue(&self, ready: Ready) {
        self.state.lock().ready.push_back(ready);
        self.wake_all();
    }

    fn keep(&self, handle: tokio::task::AbortHandle) {
        self.handles.lock().push(handle, |handle| !handle.is_finished());
    }

    /// Stop the engine's loop. It no longer drives the threads from now on, though tokio drops its task (and its
    /// [`Driving`]) later: the next thread that waits starts another.
    fn abort_own(&self) {
        for handle in std::mem::take(&mut self.handles.lock().items) {
            handle.abort();
        }
        let mut state = self.state.lock();
        if matches!(state.driver, Some(Driver::Loop(_))) {
            state.driver = None;
        }
    }

    /// The deadline of the next timer, if any.
    fn next_deadline(&self) -> Option<Instant> {
        self.state.lock().timers.next_deadline()
    }

    /// Fire the timers that are due, in their order: each puts its continuation behind those that came before it.
    fn fire_timers(&self) {
        let now = Instant::now();
        let due: Vec<(TimerKey, Timer)> = {
            let mut state = self.state.lock();
            let mut due = Vec::new();
            while let Some((at, timer)) = state.timers.pop_due(now) {
                // an embedder's wait stays pending, from now until its turn, under the same lock it left the timers
                if let Timer::Host(waker) = &timer {
                    state.turns.insert(at, waker.clone());
                }
                due.push((at, timer));
            }
            due
        };
        for (at, timer) in due {
            match timer {
                Timer::Thread { key, generation } => self.push(Continuation::Due { key, generation }),
                Timer::Resume(ready) => self.push(Continuation::Resume(ready)),
                Timer::Waker(waker) => waker.wake(),
                Timer::Host(_) => self.push(Continuation::Host(at)),
            }
        }
    }
}

/// The waker of a parked thread: a wake is a continuation for that thread, valid while it is parked with this
/// generation (a wake that comes later, or twice, or for an entry the thread has replaced, is passed over).
struct ThreadWaker {
    shared: Weak<Shared>,
    key: Key,
    generation: u64,
}

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        if let Some(shared) = self.shared.upgrade() {
            shared.push(Continuation::Due { key: self.key, generation: self.generation });
        }
    }
}

thread_local! {
    /// How many schedulers are resuming a thread on this OS thread now (one inside another when a thread a scheduler
    /// resumes drives another engine).
    static STEPPING: Cell<usize> = const { Cell::new(0) };
    /// The last host call that went pending on this OS thread: the call a thread the scheduler resumed waits in when
    /// it stops waiting (the call is the last thing a thread does before it stops).
    static PENDING: RefCell<Option<Arc<dyn Release>>> = const { RefCell::new(None) };
    /// What the thread that last went pending on this OS thread waits in, with the thread's key: let go of if the
    /// thread may not yield there ([`refused`]). A thread that yields leaves it behind; the next one that goes pending
    /// replaces it.
    static YIELDING: RefCell<Option<(Key, Abandon)>> = const { RefCell::new(None) };
}

/// What a thread that went pending waits in, to let go of if its yield is refused.
enum Abandon {
    /// The host call it polls itself: a thread the scheduler or the embedder resumes. Not kept alive by this: a call
    /// dropped meanwhile has nothing left to let go of.
    Call(Weak<dyn Release>),
    /// Its entry in the scheduler, which holds its call: a coroutine the script resumed itself ([`wait_yielding`]).
    Parked { shared: Weak<Shared>, key: Key, generation: u64 },
}

/// A host call went pending in the thread running now: if the thread stops now, this is the call it waits in (in a
/// thread the scheduler resumes), and if it may not yield here, the call is let go of ([`refused`]).
pub(crate) fn note_pending(lua: &Lua, call: Arc<dyn Release>) {
    let thread = key(&lua.current_thread());
    YIELDING.with(|yielding| *yielding.borrow_mut() = Some((thread, Abandon::Call(Arc::downgrade(&call)))));
    if STEPPING.with(|stepping| stepping.get() > 0) {
        PENDING.with(|pending| *pending.borrow_mut() = Some(call));
    }
}

/// The thread running now went pending where it may not yield (inside a `table.sort` comparator, a metamethod, the
/// top level of a module the Lua 5.1 loaders find by name): its yield fails as Lute's does ("attempt to yield across
/// metamethod/C-call boundary"), so nothing will poll the call it went pending in again. The call is let go of now
/// (its future dropped: a [`sleep`]'s timer taken out, a child process killed), not when the collector frees it: a
/// timer left behind kept a run going for its whole time after a script caught the error, and woke the thread later
/// where it waited for something else. (Lute leaves its libuv timer behind: it keeps the loop alive, and its resume
/// lands wherever the thread waits next.)
fn refused(lua: &Lua) {
    let Some((thread, abandon)) = YIELDING.with(|yielding| yielding.borrow_mut().take()) else { return };
    if thread != key(&lua.current_thread()) {
        return;
    }
    match abandon {
        Abandon::Call(call) => {
            if let Some(call) = call.upgrade() {
                call.release();
            }
        }
        Abandon::Parked { shared, key, generation } => {
            let parked = shared.upgrade().and_then(|shared| shared.state.lock().take_parked(key, generation));
            release(parked);
        }
    }
}

/// What an async host function yields with when its call goes pending ([`on_refusable_yield`]): Luau's own
/// `coroutine.yield`, after letting go of the call when the thread may not yield here. `isyieldable` answers for the
/// frame that yields, as it is called from the same Luau frame as `yield`.
const YIELD: &str = r"
local yield, isyieldable, refused = ...
return function(...)
    if not isyieldable() then
        refused()
    end
    return yield(...)
end
";

/// The chunk name of mlua's async wrapper (`=__mlua_async_poll`, mlua 0.12 `state/raw.rs`), which [`YIELD`] takes.
const ASYNC_WRAPPER: &str = "=__mlua_async_poll";

/// The globals an async host function is made over ([`on_refusable_yield`]), kept with the engine.
struct YieldGlobals {
    globals: mlua::Table,
    /// The `coroutine.yield` and `coroutine.isyieldable` the wrapper was made over: an embedder that replaces either
    /// before its next registration gets a wrapper over the new one, as each registration reads the current one.
    made_over: (Function, Function),
}

/// Runs `make` with the running thread's globals set to a table whose `coroutine.yield` is [`YIELD`], over the
/// engine's own `coroutine` ([`built_ins`](crate::engine::built_ins)), and puts the script's back afterwards: mlua
/// takes `coroutine.yield` from the globals as it makes an async function (`Lua::create_async_function`), so a
/// script that shadows `coroutine` changes nothing, and a call that goes pending where the thread may not yield is let
/// go of ([`refused`]).
///
/// Where the yield cannot be set up, `make` runs on the globals as they are, as it always did
/// ([`on_built_ins`](crate::engine::on_built_ins)), and a refused yield's call is let go of only when the collector
/// frees it: an embedder's state with no `coroutine` library (mlua loads it as it makes the function), and one that
/// mlua sandboxed (`Lua::sandbox(true)`), which refuses a swap of its globals.
///
/// The whole of it, from reading the script's globals to putting them back, holds the engine's lock (`Lua::scope`):
/// each step takes the lock on its own, so a registration on another OS thread could otherwise read this one's
/// temporary table as the globals and put it back last, leaving the engine with nothing but a `coroutine`. The
/// script's globals are put back however the registration ends, a panic included ([`Restore`]).
///
/// # Errors
/// What `make` fails with; any other failure to set the yield up (an embedder's interrupt, no memory); the script's
/// globals cannot be put back.
pub(crate) fn on_refusable_yield<T>(lua: &Lua, make: impl FnOnce() -> mlua::Result<T>) -> mlua::Result<T> {
    lua.scope(|_| {
        let own = lua.globals();
        let Some(globals) = yield_globals(lua)? else {
            return crate::engine::on_built_ins(lua, make);
        };
        if let Err(error) = lua.set_globals(globals) {
            sandboxed(error)?;
            return crate::engine::on_built_ins(lua, make);
        }
        let restore = Restore { lua, own: Some(own) };
        #[cfg(test)]
        swapped(lua);
        let result = make();
        restore.finish()?;
        result
    })
}

/// The script's globals while a registration's temporary ones are in place ([`on_refusable_yield`]): put back by
/// [`Restore::finish`], or when dropped, so a registration that panics (an embedder's interrupt callback, say) does
/// not leave the temporary table as the engine's globals.
struct Restore<'lua> {
    lua: &'lua Lua,
    own: Option<mlua::Table>,
}

impl Restore<'_> {
    /// Put the script's globals back, saying whether that failed.
    fn finish(mut self) -> mlua::Result<()> {
        self.own.take().map_or(Ok(()), |own| self.lua.set_globals(own))
    }
}

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        if let Some(own) = self.own.take() {
            let _ = self.lua.set_globals(own);
        }
    }
}

/// Tests only: what runs while a registration's temporary globals are in place ([`on_refusable_yield`]).
#[cfg(test)]
pub(crate) struct WhileSwapped(pub(crate) Arc<dyn Fn() + Send + Sync>);

/// Tests only: run the engine's [`WhileSwapped`], if it has one.
#[cfg(test)]
fn swapped(lua: &Lua) {
    let hook = lua.app_data_ref::<WhileSwapped>().map(|hook| hook.0.clone());
    if let Some(hook) = hook {
        hook();
    }
}

/// mlua's refusal to swap the globals of a state it sandboxed (`Lua::set_globals`, mlua 0.12 `state.rs`).
const SANDBOXED: &str = "cannot change globals in a sandboxed Lua state";

/// `Ok` for mlua's refusal to swap a sandboxed state's globals ([`SANDBOXED`]); any other error as it is.
fn sandboxed(error: mlua::Error) -> mlua::Result<()> {
    match error {
        mlua::Error::RuntimeError(message) if message == SANDBOXED => Ok(()),
        error => Err(error),
    }
}

/// The globals of [`on_refusable_yield`], over the engine's `coroutine.yield` and `coroutine.isyieldable` as they are
/// now: kept with the engine while they stay the same, made again when the embedder has replaced either (or the
/// engine's app data is borrowed now); `None` when the engine has no `coroutine` library with both (mlua loads it
/// itself as it makes an async function).
fn yield_globals(lua: &Lua) -> mlua::Result<Option<mlua::Table>> {
    let built_ins = crate::engine::built_ins(lua)?;
    // looked up raw: an embedder's table may raise from `__index` for what it does not offer, and mlua needs only
    // `yield`, which it reads itself
    let Value::Table(coroutine) = built_ins.raw_get::<Value>("coroutine")? else { return Ok(None) };
    let (Value::Function(yield_), Value::Function(isyieldable)) =
        (coroutine.raw_get::<Value>("yield")?, coroutine.raw_get::<Value>("isyieldable")?)
    else {
        return Ok(None);
    };
    let made_over = (yield_, isyieldable);
    let kept = lua
        .app_data_ref::<YieldGlobals>()
        .filter(|kept| kept.made_over == made_over)
        .map(|kept| kept.globals.clone());
    if let Some(globals) = kept {
        return Ok(Some(globals));
    }
    let (yield_, isyieldable) = made_over.clone();
    let refused = lua.create_function(|lua, ()| {
        refused(lua);
        Ok(())
    })?;
    // named as mlua's own async wrapper, which calls it and for which it yields: mlua knows a thread suspended in an
    // async call by the name of the function that yielded (dropping the thread's call then drops its future, mlua's
    // `AsyncThread::drop`), and a stack trace writes both as the one native frame Lute has there (`report`)
    let chunk = lua.load(YIELD).set_name(ASYNC_WRAPPER).set_environment(built_ins);
    let wrapper: Function = chunk.call((yield_, isyieldable, refused))?;
    let globals = lua.create_table()?;
    let library = lua.create_table()?;
    library.raw_set("yield", wrapper)?;
    globals.raw_set("coroutine", library)?;
    let _ = lua.try_set_app_data(YieldGlobals { globals: globals.clone(), made_over });
    Ok(Some(globals))
}

/// A live handle: while one is held, a [`Scheduler::run`] does not end, as Lute's loop stays alive while libuv has
/// an active handle.
/// Dropping it (on a thread of the VM's: closing the handle, or the collector) lets the run end, and calls that
/// arrive afterwards are dropped, as Lute's closed handle drops its events.
pub struct Hold {
    shared: Weak<Shared>,
    id: u64,
}

impl Drop for Hold {
    fn drop(&mut self) {
        if let Some(shared) = self.shared.upgrade() {
            let mut state = shared.state.lock();
            state.holds = state.holds.saturating_sub(1);
            let callback = state.callbacks.remove(&self.id);
            drop(state);
            drop(callback);
            shared.wake_all();
        }
    }
}

/// What a native module calls the script back through from outside the VM (a watcher's thread): each call runs the
/// [`Hold`]'s callback on a new thread at the back of the FIFO, as Lute's `scheduleLuauCallback` does. It holds no
/// Lua value, so any thread may keep and drop it.
#[derive(Clone)]
pub struct Callbacks {
    shared: Weak<Shared>,
    id: u64,
}

impl Callbacks {
    /// Run the callback on a thread of its own, with the arguments `args` builds when its turn comes. Does nothing
    /// once the engine is gone; dropped when its turn comes if the handle was let go meanwhile.
    pub fn call(&self, args: impl FnOnce(&Lua) -> mlua::Result<MultiValue> + Send + 'static) {
        if let Some(shared) = self.shared.upgrade() {
            shared.push(Continuation::Callback { hold: self.id, args: Box::new(args) });
        }
    }
}

/// An engine's scheduler (app data). The only way to give an engine one is
/// [`install_runtime_state`](crate::install_runtime_state), which also makes its loop function: a scheduler set as app
/// data without it could never start a loop, so none can be made outside this crate.
pub struct Scheduler {
    shared: Arc<Shared>,
}

impl Drop for Scheduler {
    fn drop(&mut self) {
        self.shared.abort_own();
    }
}

/// Wait for a continuation, or for the next timer's deadline if there is one.
async fn next_event(shared: &Shared, listening: Pin<&mut tokio::sync::futures::Notified<'_>>) {
    let event = wait_for_event(shared, listening);
    #[cfg(test)]
    let event = told_when_pending(shared, event);
    event.await;
}

/// Tests only: `event`, with [`Shared::idle`] told once it has polled `Pending`, when the run truly waits: a wake left
/// over from before (a `Notify` permit) has not ended it at once, so what wakes it is what comes after the signal.
#[cfg(test)]
async fn told_when_pending(shared: &Shared, event: impl Future<Output = ()>) {
    let mut event = std::pin::pin!(event);
    let mut told = false;
    std::future::poll_fn(|cx| {
        let polled = event.as_mut().poll(cx);
        if polled.is_pending() && !told {
            told = true;
            if let Some(idle) = &*shared.idle.lock() {
                let _ = idle.send(());
            }
        }
        polled
    })
    .await;
}

/// The wait of [`next_event`].
async fn wait_for_event(shared: &Shared, listening: Pin<&mut tokio::sync::futures::Notified<'_>>) {
    match shared.next_deadline() {
        Some(at) => {
            tokio::select! {
                () = listening => {}
                () = tokio::time::sleep_until(at) => {}
            }
        }
        None => listening.await,
    }
}

/// A listener for the scheduler's next wake, enabled now: a driver makes one before it looks for work, so a wake
/// after the look ends its wait ([`next_event`]).
fn listen(shared: &Shared) -> tokio::sync::futures::Notified<'_> {
    shared.wake.notified()
}

/// The end of a run with no work left: its driver is let go of under the same lock as the last look for work, so a
/// host call that queues work after the look finds no driver and starts a loop, and work queued before it keeps the
/// run going. Whether the run is done.
fn release_if_done(shared: &Shared, driving: Option<&Driving>) -> bool {
    let mut state = shared.state.lock();
    let done = !state.has_work();
    if done && driving.is_some_and(|driving| state.driver == Some(driving.driver)) {
        state.driver = None;
    }
    done
}

impl Scheduler {
    /// Tests only: a scheduler with a registry of its own.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self::with_life(Life::new())
    }

    /// A scheduler whose loop registers with `life`: shutting the script down stops its threads. Not installed yet:
    /// [`install_runtime_state`](crate::install_runtime_state) makes its loop function and sets it as app data.
    #[must_use]
    pub(crate) fn with_life(life: Life) -> Self {
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(State::default()),
                wake: Notify::new(),
                life,
                handles: Mutex::new(Pruned::new()),
                tasks: Mutex::new(Pruned::new()),
                had_errors: AtomicBool::new(false),
                step: OnceLock::new(),
                close: OnceLock::new(),
                lua: OnceLock::new(),
                #[cfg(test)]
                idle: Mutex::new(None),
                #[cfg(test)]
                reserved: Mutex::new(None),
                #[cfg(test)]
                stepped: Mutex::new(Vec::new()),
                #[cfg(test)]
                before_release: Mutex::new(None),
            }),
        }
    }

    /// Run `main` as the main chunk, on the scheduler, until no work is left: Lute's `runToCompletion`. The main
    /// chunk is the first thread in the FIFO; then every thread it starts runs in its turn, and the run ends when
    /// nothing is ready, nothing is parked, no timer is set and no handle is held. It also ends when the engine's
    /// [`Life`] is shut down.
    ///
    /// # Errors
    /// What the main chunk raised, at once (the threads still waiting are left as they are); an error of the engine.
    pub async fn run(lua: &Lua, main: Function) -> mlua::Result<()> {
        Self::run_with(lua, main, MultiValue::new()).await
    }

    /// [`Scheduler::run`], with `args` as the main chunk's first resume arguments: its `...`, as Lute's main thread gets
    /// what was run and its arguments, with no frame of the engine's below it.
    ///
    /// # Errors
    /// As [`Scheduler::run`].
    pub async fn run_with(lua: &Lua, main: Function, args: MultiValue) -> mlua::Result<()> {
        let shared = shared(lua)?;
        let thread = lua.create_thread(main)?;
        let main_thread = thread.clone();
        let step = step_function(lua, &shared)?;
        // the main thread's record (and its key) is made before the state is locked: making it enters the engine
        let main = Ready::new(Managed::new(thread, Kind::Main), args);
        // the run drives the threads until it ends, unless the engine's loop already does
        let driving = {
            let mut state = shared.state.lock();
            state.next_id += 1;
            let driver = Driver::Run(state.next_id);
            let owned = state.driver.is_none();
            if owned {
                state.driver = Some(driver);
            }
            state.main = Some(Main::Running);
            state.ready.push_back(main);
            owned.then(|| Driving { shared: Arc::downgrade(&shared), driver })
        };
        let closed = shared.life.closed();
        tokio::pin!(closed);
        loop {
            // listening before looking: a wake from now on (another driver's step, a host call's timer) ends the wait
            let listening = listen(&shared);
            tokio::pin!(listening);
            listening.as_mut().enable();
            // a run is never refused a step (`None` is only for a loop)
            let stepped = panics::caught_sync(|| step.call::<Option<bool>>(()))
                .unwrap_or_else(|message| Err(panics::error(&message)))?
                .unwrap_or(false);
            let main = shared.state.lock().main.take();
            match main {
                Some(Main::Failed(error)) => {
                    // with the frames of a module whose table the engine's `require` raised to it, for the report
                    return Err(crate::report::thread_failed(lua, &main_thread, error));
                }
                other => shared.state.lock().main = other,
            }
            if stepped {
                tokio::task::yield_now().await;
                continue;
            }
            if !work_left(lua, &shared) {
                #[cfg(test)]
                {
                    let before_release = shared.before_release.lock().take();
                    if let Some(before_release) = before_release {
                        before_release(&shared);
                    }
                }
                if release_if_done(&shared, driving.as_ref()) {
                    return Ok(());
                }
            }
            tokio::select! {
                () = next_event(&shared, listening) => {}
                () = &mut closed => return Ok(()),
            }
        }
    }

    /// Stop this scheduler's work (its loop; servers, workers and listeners the script started stay up), then report
    /// the `@neoc/task` tasks that failed and that nobody awaited, to stderr, those not said already. What an embedder
    /// that drives the engine itself calls when the script is done; after [`Scheduler::run`] there is nothing left to
    /// stop.
    ///
    /// (Synchronous: a future that held an engine's app data across an `.await` was not `Send`, which the top-level
    /// future of `neoc run` must be.)
    pub fn wait_all(&self) {
        self.shared.abort_own();

        let tasks = std::mem::take(&mut self.shared.tasks.lock().items);
        for (error, said) in tasks.iter().filter_map(|task| task.unobserved_error()) {
            self.shared.had_errors.store(true, Ordering::Relaxed);
            if !said {
                eprintln!("error in un-awaited task: {error}");
            }
        }
    }

    /// Whether a thread failed while nothing waited for it: a `@neoc/task` task [`Scheduler::wait_all`] counted, or a
    /// thread of `@lute/task` (reported when it failed).
    #[must_use]
    pub fn had_task_errors(&self) -> bool {
        self.shared.had_errors.load(Ordering::Relaxed)
    }
}

/// The scheduler state of `lua`, without keeping its app data borrowed (a script's code may set app data).
fn shared(lua: &Lua) -> mlua::Result<Arc<Shared>> {
    lua.app_data_ref::<Scheduler>()
        .map(|scheduler| scheduler.shared.clone())
        .ok_or_else(|| mlua::Error::runtime("this engine has no task scheduler (`install_runtime_state`)"))
}

/// Make `coroutine.close` tell the scheduler: a thread the script closes leaves it at once (a parked `@neoc/task` task
/// ends as cancelled, and whoever awaits it goes on; what it waited on is let go of). Called when the scheduler is
/// installed, before the built-ins are made read-only; the engine's frozen copy of them
/// ([`built_ins`](crate::engine::built_ins)), which the host's own Luau runs on, gets the same `close`.
///
/// # Errors
/// The engine has no scheduler, or Luau cannot allocate the wrapper.
pub fn install_close(lua: &Lua) -> mlua::Result<()> {
    let shared = shared(lua)?;
    let Value::Table(coroutine) = lua.globals().get::<Value>("coroutine")? else {
        return Ok(());
    };
    let Value::Function(close) = coroutine.raw_get::<Value>("close")? else {
        return Ok(());
    };
    if shared.close.set(close.clone()).is_err() {
        return Ok(());
    }
    let weak = Arc::downgrade(&shared);
    let closed = lua.create_function(move |lua, thread: Thread| {
        if let Some(shared) = weak.upgrade() {
            forget(lua, &shared, &thread);
        }
        Ok(())
    })?;
    let wrapper: Function = lua
        .load(
            r"
            local close, closed = ...
            local function finish(co, ...)
                closed(co)
                return ...
            end
            return function(co)
                return finish(co, close(co))
            end
            ",
        )
        .set_name("=coroutine.close")
        .call((close, closed))?;
    // the globals' `coroutine`, and the engine's frozen copy of it (`engine::built_ins`), which the host's own Luau uses
    let copy = match crate::engine::built_ins(lua)?.raw_get::<Value>("coroutine")? {
        Value::Table(copy) if copy != coroutine => Some(copy),
        _ => None,
    };
    for library in std::iter::once(coroutine).chain(copy) {
        let frozen = library.is_readonly();
        library.set_readonly(false);
        let set = library.raw_set("close", wrapper.clone());
        library.set_readonly(frozen);
        set?;
    }
    Ok(())
}

/// A thread that was closed (by the script, or by [`let_go`]), or that ended where the scheduler did not see it (the
/// script finished it with `coroutine.resume`): it leaves the scheduler (a task ends as cancelled and its record goes),
/// what it waited on is let go of, whether it was parked or queued (a wake had queued it, or a `delay`), and its
/// delayed resumes are dropped.
fn forget(lua: &Lua, shared: &Shared, thread: &Thread) {
    let key = key(thread);
    let (gone, resumes, task) = {
        let mut state = shared.state.lock();
        (state.unpark(key), state.take_resumes(key), state.task_threads.get(&key).cloned())
    };
    // a task ends as cancelled whatever entry of its thread's came first (a resume queued before the script resumed
    // it itself into a wait, say)
    let managed = task
        .as_ref()
        .or_else(|| gone.as_ref().map(|parked| &parked.managed))
        .or_else(|| resumes.first().map(|ready| &ready.managed));
    match managed {
        Some(managed) => ended_unrun(lua, shared, managed),
        None => crate::package::abandon(lua, thread),
    }
    release(gone);
    for ready in resumes {
        ready.release();
    }
}

/// A thread that leaves the scheduler without ending: a task's outcome is that it was cancelled, and the module top
/// levels it was running are given up.
fn ended_unrun(lua: &Lua, shared: &Shared, managed: &Managed) {
    if let Kind::Task(task) = &managed.kind {
        task.complete(shared, Outcome::Cancelled);
        shared.task_gone(managed.key());
    }
    crate::package::abandon(lua, &managed.thread);
}

/// Let a cancelled task's thread go, as Lute's `task.cancel` does (`coroutine.close`): a suspended thread is closed
/// with Luau's own `coroutine.close`, then it leaves the scheduler whatever it was doing ([`forget`]): its record goes
/// (also when it had ended already, where the scheduler did not see it), what it waited on is let go of, its places in
/// the FIFO and its delays are dropped, and the module top levels it was running are given up. Never called for a
/// running thread (the callers let go of one once it has stopped).
fn let_go(lua: &Lua, shared: &Shared, thread: &Thread) {
    if thread.status() == ThreadStatus::Resumable
        && let Some(close) = shared.close.get()
    {
        let _ = close.call::<MultiValue>(thread.clone());
    }
    forget(lua, shared, thread);
}

#[cfg(test)]
thread_local! {
    /// Tests only: the next step function made on this thread cannot be made, as under a memory limit.
    pub(crate) static NO_STEP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The function that runs one [`step`] with the VM locked (made once per engine): called with nothing by a run, and
/// with its id by a loop ([`drive`]), which steps only while it is still the driver, checked in the same locked call as
/// the step, so a loop the embedder stopped never steps again, however its start and the stop interleave. Whether a
/// thread was ready; `None` to a loop that is no longer the driver.
fn step_function(lua: &Lua, shared: &Arc<Shared>) -> mlua::Result<Function> {
    if let Some(step) = shared.step.get() {
        return Ok(step.clone());
    }
    #[cfg(test)]
    if NO_STEP.with(std::cell::Cell::take) {
        return Err(mlua::Error::MemoryError("not enough memory".to_owned()));
    }
    let weak = Arc::downgrade(shared);
    let step = lua.create_function(move |lua, looping: Option<u64>| match weak.upgrade() {
        Some(shared) => {
            if let Some(id) = looping
                && shared.state.lock().driver != Some(Driver::Loop(id))
            {
                return Ok(None);
            }
            step(lua, &shared).map(Some)
        }
        None => Ok(Some(false)),
    })?;
    let _ = shared.step.set(step.clone());
    Ok(step)
}

/// Make sure something drives the threads of `lua`'s scheduler: an engine nothing [`Scheduler::run`]s gets a loop of
/// its own, a task registered with its [`Life`], started once.
///
/// Nothing is started while there is nothing to drive (a task that ended in its first slice), nor outside a tokio
/// runtime (a script run with `exec`): a later call starts the loop once there is work and a runtime.
fn ensure_driven(lua: &Lua, shared: &Arc<Shared>) {
    // made when the scheduler was installed ([`install_step`]): a scheduler set up some other way starts no loop
    let Some(step) = shared.step.get().cloned() else { return };
    // an engine that a library's threads take turns in has neoc's runtime for its loop, not theirs
    let home = crate::moved::Home::of(lua);
    let _in = home.as_ref().map(|home| home.runtime.enter());
    let driving = {
        let mut state = shared.state.lock();
        if state.driver.is_some() || !state.has_work() || tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        state.next_id += 1;
        let driver = Driver::Loop(state.next_id);
        state.driver = Some(driver);
        Driving { shared: Arc::downgrade(shared), driver }
    };
    let weak_lua = lua.weak();
    let weak = Arc::downgrade(shared);
    let handle = shared
        .life
        .spawn(drive(weak_lua, weak, step, driving, home.as_ref().map(|home| home.inside.clone())))
        .abort_handle();
    // the embedder may stop the loop here, before its abort handle is kept: the loop then never steps ([`drive`])
    #[cfg(test)]
    {
        let reserved = shared.reserved.lock().take();
        if let Some(reserved) = reserved {
            reserved(shared);
        }
    }
    shared.keep(handle);
}

/// Make the loop's step function of `scheduler`, in `lua`, before the scheduler is installed
/// ([`install_runtime_state`](crate::install_runtime_state)): starting a loop then only reuses it, so a loop never
/// fails to start for want of memory, after a script has queued work for it.
///
/// # Errors
/// The engine cannot allocate the function (a memory limit).
pub(crate) fn install_step(lua: &Lua, scheduler: &Scheduler) -> mlua::Result<()> {
    step_function(lua, &scheduler.shared).map(drop)
}

/// The loop of an engine the embedder drives: step while threads are ready, wait for a continuation or the next timer
/// when none is. It drives the threads for as long as `driving` is the engine's driver: each step checks it, under the
/// lock its reservation and its stop take, so a loop the embedder stopped ends, even one whose abort handle was not
/// kept yet when it was stopped.
///
/// Each step of an engine that a library's threads take turns in is a visit to it (`inside`), so it may be done on the
/// thread of whoever is in it, and this task holds no thread while it waits for that.
async fn drive(
    lua: mlua::WeakLua,
    shared: Weak<Shared>,
    step: Function,
    driving: Driving,
    inside: Option<neoc_moved::Inside>,
) {
    let (Driver::Loop(id) | Driver::Run(id)) = driving.driver;
    loop {
        let Some(shared) = shared.upgrade() else { return };
        // listening before looking, as a run does
        let listening = listen(&shared);
        tokio::pin!(listening);
        listening.as_mut().enable();
        let stepped = {
            if lua.try_upgrade().is_none() {
                return;
            }
            let done = match &inside {
                None => panics::caught_sync(|| step.call::<Option<bool>>(id)),
                Some(inside) => {
                    let (tell, told) = tokio::sync::oneshot::channel();
                    let (step, runtime) = (step.clone(), tokio::runtime::Handle::current());
                    inside.run(move || {
                        let _in = runtime.enter();
                        let _gone = tell.send(panics::caught_sync(|| step.call::<Option<bool>>(id)));
                    });
                    // it is dropped untold when the engine is gone
                    let Ok(done) = told.await else { return };
                    done
                }
            };
            match done {
                Ok(Ok(None)) => return,
                Ok(Ok(Some(stepped))) => {
                    #[cfg(test)]
                    shared.stepped.lock().push(driving.driver);
                    stepped
                }
                Ok(Err(error)) => {
                    eprintln!("error in the task scheduler: {error}");
                    false
                }
                Err(message) => {
                    eprintln!("error in the task scheduler: {}", panics::error(&message));
                    false
                }
            }
        };
        if stepped {
            tokio::task::yield_now().await;
        } else {
            next_event(&shared, listening).await;
        }
    }
}

/// One turn of Lute's loop, with the VM locked: fire the timers that are due, take in every continuation, then resume
/// the thread at the front of the FIFO. `false` when no thread was ready. A continuation that cannot be taken in (a
/// callback whose arguments fail) fails the step once the others are taken in, so none is lost with it; the thread at
/// the front waits for the next step.
fn step(lua: &Lua, shared: &Arc<Shared>) -> mlua::Result<bool> {
    shared.fire_timers();
    let continuations = std::mem::take(&mut shared.state.lock().continuations);
    let mut failed = None;
    for continuation in continuations {
        if let Err(error) = take_in(lua, shared, continuation) {
            failed.get_or_insert(error);
        }
    }
    if let Some(error) = failed {
        return Err(error);
    }
    let next = shared.state.lock().ready.pop_front();
    let ready = match next {
        None => return Ok(false),
        Some(Turn::Thread(ready)) => ready,
        Some(Turn::Host(at)) => {
            // the turn of an embedder's wait: the embedder resumes its thread (a wait dropped meanwhile wakes nothing)
            let waker = shared.state.lock().turns.remove(&at);
            if let Some(waker) = waker {
                waker.wake();
            }
            return Ok(true);
        }
    };
    if ready.managed.thread.status() != ThreadStatus::Resumable {
        // closed (or ended) before its turn came: passed over, as Lute passes over a closed thread
        ended_unrun(lua, shared, &ready.managed);
        ready.release();
        return Ok(true);
    }
    // the thread polls the call it waits in itself, if any; a cancelled task that is not resumed lets go of it
    let Ready { managed, args, release } = ready;
    resume(lua, shared, managed, args, release);
    Ok(true)
}

fn take_in(lua: &Lua, shared: &Arc<Shared>, continuation: Continuation) -> mlua::Result<()> {
    match continuation {
        Continuation::Due { key, generation } => {
            let mut state = shared.state.lock();
            if let Some(Parked { managed, wait, .. }) = state.take_parked(key, generation) {
                let ready = match wait {
                    // a wake means its call can be polled again, not that it has ended: it is let go of if the thread
                    // leaves before its turn
                    Waiting::Native(release) => Ready { managed, args: MultiValue::new(), release },
                    Waiting::Timer { args, .. } => Ready::new(managed, args),
                };
                state.ready.push_back(ready);
            }
        }
        Continuation::Resume(ready) => shared.state.lock().ready.push_back(ready),
        Continuation::Host(at) => shared.state.lock().ready.push_host(at),
        Continuation::Cancelled { key } => {
            // a task cancelled while its thread ran: let go of the thread wherever it stopped (parked, queued, delayed,
            // or suspended where the script resumed it), unless it has been let go of meanwhile
            let task = shared.state.lock().task_threads.get(&key).map(|task| task.thread.clone());
            if let Some(thread) = task {
                let_go(lua, shared, &thread);
            }
        }
        Continuation::Callback { hold, args } => {
            let callback = shared.state.lock().callbacks.get(&hold).cloned();
            let Some(callback) = callback else {
                return Ok(());
            };
            let thread = lua.create_thread(callback)?;
            // the native module's code: a panic in it fails this continuation, as an error does, not the others
            let args =
                panics::caught_sync(|| args(lua)).unwrap_or_else(|message| Err(panics::error(&message)))?;
            shared.queue(Ready::new(Managed::new(thread, Kind::Lute), args));
        }
        Continuation::Report(task, error) => task.report_unawaited(shared, &error),
    }
    Ok(())
}

/// Whether a run has anything left to wait for: a thread ready or parked, a continuation, a timer, a live handle. A
/// parked thread the script closed meanwhile is dropped here first, and what it waited on let go of.
fn work_left(lua: &Lua, shared: &Shared) -> bool {
    let parked: Vec<(Key, Thread)> = shared
        .state
        .lock()
        .parked
        .iter()
        .map(|(key, parked)| (*key, parked.managed.thread.clone()))
        .collect();
    // a thread's status is read without the state locked (it locks the engine)
    let ended: Vec<Key> = parked
        .into_iter()
        .filter(|(_, thread)| thread.status() != ThreadStatus::Resumable)
        .map(|(key, _)| key)
        .collect();
    let gone: Vec<Parked> = {
        let mut state = shared.state.lock();
        ended.into_iter().filter_map(|key| state.unpark(key)).collect()
    };
    for parked in gone {
        ended_unrun(lua, shared, &parked.managed);
        release(Some(parked));
    }
    shared.state.lock().has_work()
}

/// How one resume of a thread ended.
enum Resumed {
    /// It waits in an async host function.
    Waiting,
    /// It yielded (`coroutine.yield`, `task.deferSelf`): whoever made it yield queues it again, or nobody does.
    Yielded,
    /// It returned these values.
    Returned(Vec<Value>),
    /// It raised this error.
    Failed(mlua::Error),
    /// It could not be resumed (it had ended or was closed).
    Dead,
}

/// Resume `thread` with `args` until it next stops, with `waker` given to the futures it waits on.
fn poll_once(thread: &Thread, args: MultiValue, waker: &Waker) -> Resumed {
    let Ok(mut stream) = thread.clone().into_async::<MultiValue>(args) else {
        return Resumed::Dead;
    };
    let mut cx = Context::from_waker(waker);
    match panics::caught_sync(|| Pin::new(&mut stream).poll_next(&mut cx)) {
        Err(message) => Resumed::Failed(panics::error(&message)),
        Ok(Poll::Pending) => Resumed::Waiting,
        // the stream of a thread `into_async` took has a first item: it ends at once only for a thread that cannot be
        // resumed, which `into_async` refuses
        Ok(Poll::Ready(next)) => next.map_or(Resumed::Dead, |next| match next {
            Err(error) => Resumed::Failed(error),
            Ok(_) if thread.status() == ThreadStatus::Resumable => Resumed::Yielded,
            Ok(values) => Resumed::Returned(values.into_vec()),
        }),
    }
}

/// Resume a thread of the scheduler's until it next stops, in the span it was started in, and settle what it did:
/// park it, end its task, report its failure. A thread resumed while it was parked (`task.resume`) leaves its entry:
/// it parks again if it still waits. `call` is the host call a wake queued it in: it polls the call itself when it is
/// resumed, and the call is let go of when it is not (a cancelled task).
fn resume(
    lua: &Lua,
    shared: &Arc<Shared>,
    managed: Managed,
    args: MultiValue,
    call: Option<Arc<dyn Release>>,
) {
    let key = managed.key();
    if managed.cancelled() {
        // a cancelled task never runs again, whoever resumes it (`task.resume` of a task that cancelled itself and
        // stopped where the script resumed it, before the scheduler's next step let it go), so it takes nothing its
        // wait got (a chunk of input meant for the next reader): it is let go of instead, with the call a wake queued
        // it in (a task cancelled after the step took the wake in: its queued entry, which held the call, is gone)
        let_go(lua, shared, &managed.thread);
        if let Some(call) = call {
            call.release();
        }
        return;
    }
    drop(call);
    let (generation, superseded) = {
        let mut state = shared.state.lock();
        // what it waited on is what it waits on again (the same call) or is over; its timer, if any, is superseded
        let superseded = state.unpark(key);
        state.stepping.push(managed.clone());
        (state.next_generation(), superseded)
    };
    drop(superseded);
    let waker = Waker::from(Arc::new(ThreadWaker { shared: Arc::downgrade(shared), key, generation }));
    let resumed = {
        let _span = managed.span.enter();
        STEPPING.with(|stepping| stepping.set(stepping.get() + 1));
        PENDING.with(|pending| pending.borrow_mut().take());
        let resumed = poll_once(&managed.thread, args, &waker);
        STEPPING.with(|stepping| stepping.set(stepping.get().saturating_sub(1)));
        resumed
    };
    let call = PENDING.with(|pending| pending.borrow_mut().take());
    let stepped = shared.state.lock().stepping.pop();
    drop(stepped);
    match resumed {
        Resumed::Waiting | Resumed::Yielded if managed.cancelled() => {
            // cancelled while it ran (by itself, or by a coroutine it resumed): let go of now it has stopped, with the
            // call it waits in, which is not parked yet
            if let (Resumed::Waiting, Some(call)) = (&resumed, call) {
                call.release();
            }
            let_go(lua, shared, &managed.thread);
        }
        Resumed::Waiting => {
            let old = shared.state.lock().park(Parked { managed, generation, wait: Waiting::Native(call) });
            drop(old);
        }
        Resumed::Yielded => {
            // a `@neoc/task` task that yields by itself (`coroutine.yield`) goes on in its next turn, as it always has,
            // unless it waits (a wait that yields to its resumer parks it first); a thread of Lute's waits for
            // whoever made it yield (`deferSelf` queued it already)
            if matches!(managed.kind, Kind::Task(_)) {
                let mut state = shared.state.lock();
                if !state.parked.contains_key(&key) && !state.ready.contains(key) {
                    state.ready.push_back(Ready::new(managed, MultiValue::new()));
                    drop(state);
                    shared.wake_all();
                }
            }
        }
        Resumed::Returned(values) => match &managed.kind {
            Kind::Task(task) => {
                shared.task_gone(key);
                task.complete(shared, Outcome::Returned(values));
            }
            Kind::Main => {
                // the run waits for this, and another driver may be the one that resumed the main chunk
                shared.state.lock().main = Some(Main::Returned);
                shared.wake_all();
            }
            Kind::Lute => {}
        },
        Resumed::Failed(error) => match &managed.kind {
            Kind::Task(task) => {
                shared.task_gone(key);
                task.complete(shared, Outcome::Failed(error.to_string()));
            }
            Kind::Main => {
                shared.state.lock().main = Some(Main::Failed(error));
                shared.wake_all();
            }
            Kind::Lute => report(lua, shared, &error),
        },
        Resumed::Dead => ended_unrun(lua, shared, &managed),
    }
}

/// A thread of `@lute/task` failed: said at once, as Lute's `Runtime::reportError` says it (the message, then the
/// stack), where the engine's log lines go if the embedder took them, else to stderr; the run's exit status says so.
fn report(lua: &Lua, shared: &Shared, error: &mlua::Error) {
    shared.had_errors.store(true, Ordering::Relaxed);
    let text = match error {
        mlua::Error::RuntimeError(message) => message.clone(),
        other => other.to_string(),
    };
    match log_sink(lua) {
        Some(sink) => sink("error", &failed_task_line(&text)),
        None => eprintln!("{text}"),
    }
}

// ---- @lute/task ----

/// The scheduler's record of `thread` (a thread it knows keeps what it is: a `@neoc/task` task resumed with
/// `task.resume` is still that task), or a new thread of Lute's.
fn managed_for(shared: &Shared, thread: Thread) -> Managed {
    let key = key(&thread);
    let known = shared.state.lock().managed(key);
    known.unwrap_or_else(|| Managed::keyed(thread, key, Kind::Lute))
}

/// Resume `thread` with `args` now, inside the call, until it first stops: `task.spawn` and `task.resume`. A thread
/// that fails is reported (Lute reports it and goes on); one that waits continues in its turn.
///
/// # Errors
/// The engine has no scheduler.
pub fn resume_now(lua: &Lua, thread: Thread, args: MultiValue) -> mlua::Result<()> {
    let shared = shared(lua)?;
    let managed = managed_for(&shared, thread);
    resume(lua, &shared, managed, args, None);
    ensure_driven(lua, &shared);
    Ok(())
}

/// Put `thread` at the back of the FIFO, to be resumed with `args` in its turn: `task.defer`.
///
/// # Errors
/// The engine has no scheduler.
pub fn defer_thread(lua: &Lua, thread: Thread, args: MultiValue) -> mlua::Result<()> {
    let shared = shared(lua)?;
    let managed = managed_for(&shared, thread);
    shared.queue(Ready::new(managed, args));
    ensure_driven(lua, &shared);
    Ok(())
}

/// Resume `thread` with `args` once `after` has passed (at the back of the FIFO then): `task.delay`. Each call is a
/// resume of its own, as each of Lute's is a timer of its own: two delays of one thread resume it twice, and a delay
/// stands whatever the thread waits on meanwhile. Closing the thread drops its delays.
///
/// # Errors
/// The engine has no scheduler.
pub fn delay_thread(lua: &Lua, after: Duration, thread: Thread, args: MultiValue) -> mlua::Result<()> {
    let shared = shared(lua)?;
    let managed = managed_for(&shared, thread);
    shared.state.lock().add_timer(after, Timer::Resume(Ready::new(managed, args)));
    shared.wake_all();
    ensure_driven(lua, &shared);
    Ok(())
}

/// A wait for the scheduler's next turn: pending once, its waker woken at once, so the waiting thread goes to the back
/// of the FIFO behind every thread queued before it. Unlike tokio's `yield_now`, the wake is not put off until the
/// runtime's task has been polled. (`task.deferSelf` in a thread the embedder resumes; `task.wait` waits on a timer
/// of no time, [`sleep`].)
pub fn next_turn() -> impl Future<Output = ()> + Send {
    let mut waited = false;
    std::future::poll_fn(move |cx| {
        if waited {
            return Poll::Ready(());
        }
        waited = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    })
}

/// A wait of `after` on the scheduler's timers, in order with `task.delay`'s, as Lute's `task.wait` waits on a libuv
/// timer: the timer is set now, in the call, and fires in a step, behind the timers due before it (a wait of no time
/// fires on the next step, after every thread queued before it). The wait ends behind every thread queued before its
/// timer fired: a thread the scheduler resumes is queued then, and a thread the embedder resumes itself (a `NeoCloud`
/// handler) is woken when its wait's place in the queue has its turn ([`Turn::Host`]); the embedder resumes it then,
/// so threads queued after that place may run before it does. Dropping the wait takes its timer out. In an engine with
/// no scheduler, tokio's sleep.
pub fn sleep(lua: &Lua, after: Duration) -> impl Future<Output = ()> + Send + use<> {
    let Ok(shared) = shared(lua) else {
        return Sleep::Tokio(Box::pin(tokio::time::sleep(after)));
    };
    let waker = futures::task::noop_waker();
    let timer = if host_waits(lua, &shared) { Timer::Host(waker) } else { Timer::Waker(waker) };
    let at = shared.state.lock().add_timer(after, timer);
    shared.wake_all();
    // a loop to fire it, in an engine the embedder drives
    ensure_driven(lua, &shared);
    Sleep::Timer { shared: Arc::downgrade(&shared), at: Some(at) }
}

/// Whether the thread running now is one the embedder resumes itself, outside the scheduler (a `NeoCloud` handler,
/// the main chunk of `exec_async`): it waits in its own future, so the end of its wait wakes the embedder, not the
/// scheduler. Inside a step every thread that waits is the scheduler's (the one it resumes, or a coroutine that one
/// resumed); outside, a coroutine the script resumed itself waits through the scheduler ([`wait_yielding`]).
fn host_waits(lua: &Lua, shared: &Shared) -> bool {
    // the state is let go of before the engine is asked (lock order)
    let stepping = !shared.state.lock().stepping.is_empty();
    !stepping && crate::lifecycle::host_resumes(lua) != Some(false)
}

/// The future of [`sleep`].
enum Sleep {
    /// A timer of the scheduler's, until it has fired (and, for an embedder's wait, until its turn has come).
    Timer {
        shared: Weak<Shared>,
        at: Option<TimerKey>,
    },
    Tokio(Pin<Box<tokio::time::Sleep>>),
}

impl Future for Sleep {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        match &mut *self {
            Self::Tokio(sleep) => sleep.as_mut().poll(cx),
            Self::Timer { shared, at } => {
                let (Some(shared), Some(key)) = (shared.upgrade(), *at) else { return Poll::Ready(()) };
                let mut state = shared.state.lock();
                if let Some(Timer::Waker(waker) | Timer::Host(waker)) = state.timers.get_mut(&key) {
                    waker.clone_from(cx.waker());
                    return Poll::Pending;
                }
                // an embedder's wait whose timer has fired waits for its turn
                if let Some(waker) = state.turns.get_mut(&key) {
                    waker.clone_from(cx.waker());
                    return Poll::Pending;
                }
                drop(state);
                *at = None;
                Poll::Ready(())
            }
        }
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        if let Self::Timer { shared, at: Some(at) } = self
            && let Some(shared) = shared.upgrade()
        {
            // its place in the queue, if it has one, is passed over when its turn comes
            let removed = {
                let mut state = shared.state.lock();
                (state.timers.remove(at), state.turns.remove(at))
            };
            drop(removed);
            // a run waiting for the timer's deadline looks again for work left
            shared.wake_all();
        }
    }
}

/// Whether `lua` has a scheduler ([`install_runtime_state`](crate::install_runtime_state)), which can resume a thread
/// that waits ([`wait_yielding`]).
#[must_use]
pub fn installed(lua: &Lua) -> bool {
    shared(lua).is_ok()
}

/// Whether the calling thread is a coroutine the script resumed itself (`coroutine.resume`) inside a thread the
/// scheduler is running: Lute yields such a coroutine to the code that resumed it when it waits, and resumes it from
/// its loop when the wait is over ([`wait_yielding`]).
#[must_use]
pub fn nested(lua: &Lua) -> bool {
    stepped(lua) == Some(true)
}

/// Where the calling thread stands to the thread the scheduler is resuming now: `Some(true)` for a coroutine the
/// script resumed itself inside it ([`nested`]), `Some(false)` for that thread itself, `None` when the scheduler is
/// resuming no thread (or the engine has no scheduler).
pub(crate) fn stepped(lua: &Lua) -> Option<bool> {
    let shared = shared(lua).ok()?;
    let stepped = shared.state.lock().stepping.last().map(Managed::key)?;
    Some(stepped != key(&lua.current_thread()))
}

/// Wait for `work` in the calling thread as Lute waits in a coroutine the script resumed itself (inside a scheduler
/// thread, [`nested`], or in the main chunk of an engine the embedder drives): the coroutine yields (nothing) to
/// whoever resumed it, and the scheduler resumes it when `work` can go on, as Lute's loop resumes the thread a
/// finished request belongs to. The thread keeps what it is to the scheduler (a `@neoc/task` task resumed by the script
/// is still that task), and `call` is let go of if the thread leaves the scheduler meanwhile. The async host functions
/// wait this way where they have to ([`lifecycle`](crate::lifecycle)).
///
/// # Errors
/// The engine has no scheduler, or the coroutine cannot yield.
pub(crate) async fn wait_yielding<F: Future>(
    lua: Lua,
    work: F,
    call: Option<Arc<dyn Release>>,
) -> mlua::Result<F::Output> {
    let shared = shared(&lua)?;
    // on a library's thread the work still needs neoc's runtime, for its clocks and sockets
    let runtime = crate::moved::Home::of(&lua).map(|home| home.runtime);
    let mut work = std::pin::pin!(work);
    let thread = lua.current_thread();
    let key = key(&thread);
    loop {
        let (generation, old) = {
            let mut state = shared.state.lock();
            let generation = state.next_generation();
            let managed =
                state.managed(key).unwrap_or_else(|| Managed::keyed(thread.clone(), key, Kind::Lute));
            let old = state.park(Parked { managed, generation, wait: Waiting::Native(call.clone()) });
            (generation, old)
        };
        drop(old);
        ensure_driven(&lua, &shared);
        let waker = Waker::from(Arc::new(ThreadWaker { shared: Arc::downgrade(&shared), key, generation }));
        let polled = {
            let _in = runtime.as_ref().map(tokio::runtime::Handle::enter);
            work.as_mut().poll(&mut Context::from_waker(&waker))
        };
        if let Poll::Ready(done) = polled {
            let gone = shared.state.lock().take_parked(key, generation);
            drop(gone);
            return Ok(done);
        }
        // the entry, and the call in it, are let go of if the coroutine may not yield here
        let abandon = Abandon::Parked { shared: Arc::downgrade(&shared), key, generation };
        YIELDING.with(|yielding| *yielding.borrow_mut() = Some((key, abandon)));
        lua.yield_with::<()>(()).await?;
    }
}

/// Put the calling thread at the back of the FIFO, for `task.deferSelf`; the caller then yields (`coroutine.yield`):
/// to the scheduler, or, in a coroutine the script resumed itself, to whoever resumed it, as in Lute. `false` when
/// the calling thread is one the embedder resumes outside the scheduler (the main chunk of an engine the embedder
/// drives itself): nothing is queued, and the caller lets the others run some other way ([`next_turn`]).
///
/// # Errors
/// The engine has no scheduler.
pub fn defer_current(lua: &Lua) -> mlua::Result<bool> {
    let shared = shared(lua)?;
    let current = lua.current_thread();
    let stepping = !shared.state.lock().stepping.is_empty();
    if !stepping && crate::lifecycle::host_resumes(lua) != Some(false) {
        return Ok(false);
    }
    // a thread being resumed by the scheduler, or a coroutine the script resumed itself (in a scheduler thread, or in
    // the main chunk of an engine the embedder drives)
    let managed = managed_for(&shared, current);
    shared.queue(Ready::new(managed, MultiValue::new()));
    ensure_driven(lua, &shared);
    Ok(true)
}

/// A handle that keeps a [`Scheduler::run`] going while it is held, and through which a native module calls
/// `callback` back from outside the VM (Lute's live libuv handle and `scheduleLuauCallback`): an `@lute/fs` watcher.
///
/// # Errors
/// The engine has no scheduler.
pub fn hold(lua: &Lua, callback: Function) -> mlua::Result<(Hold, Callbacks)> {
    let shared = shared(lua)?;
    let id = shared.new_id();
    {
        let mut state = shared.state.lock();
        state.holds += 1;
        state.callbacks.insert(id, callback);
    }
    ensure_driven(lua, &shared);
    Ok((Hold { shared: Arc::downgrade(&shared), id }, Callbacks { shared: Arc::downgrade(&shared), id }))
}

/// Park `managed` on a timer of `after`, then queue it with `args`.
fn park_for(shared: &Arc<Shared>, managed: Managed, args: MultiValue, after: Duration) {
    let old = {
        let mut state = shared.state.lock();
        let generation = state.next_generation();
        let at = state.add_timer(after, Timer::Thread { key: managed.key(), generation });
        state.park(Parked { managed, generation, wait: Waiting::Timer { at, args } })
    };
    drop(old);
    shared.wake_all();
}

// ---- @neoc/task ----

/// A `@neoc/task` task that is not running yet: the scheduler it joins, its thread and its handle.
struct Admitted {
    shared: Arc<Shared>,
    managed: Managed,
    handle: TaskHandle,
}

/// A `@neoc/task` task that is not running yet, in the span that is current now; `Err` holds the handle of a task that
/// was cancelled on the spot because the script was shut down.
fn admit(lua: &Lua, body: Function) -> mlua::Result<Result<Admitted, TaskHandle>> {
    let shared = shared(lua)?;
    let inner = Arc::new(TaskInner::new(log_sink(lua)));
    if shared.life.is_closed() {
        inner.complete(&shared, Outcome::Cancelled);
        return Ok(Err(TaskHandle { inner }));
    }
    // the task runs in a thread of the host's, which the script holds no handle to
    let thread = lua.create_thread(body)?;
    shared.lua.get_or_init(|| lua.weak());
    let key = key(&thread);
    *inner.entry.lock() = Some((Arc::downgrade(&shared), key));
    shared.tasks.lock().push(inner.clone(), |task| !task.is_finished() || task.unobserved_error().is_some());
    let handle = TaskHandle { inner: inner.clone() };
    let managed = Managed::keyed(thread, key, Kind::Task(inner));
    let replaced = shared.state.lock().task_threads.insert(managed.key(), managed.clone());
    drop(replaced);
    Ok(Ok(Admitted { shared, managed, handle }))
}

/// Start `body` as a task, called with `args`. Its first slice runs inside this call; when it stops at a wait or a
/// yield, the rest runs in its turn.
///
/// # Errors
/// The engine has no scheduler.
pub fn spawn(lua: &Lua, body: Function, args: MultiValue) -> mlua::Result<TaskHandle> {
    let Admitted { shared, managed, handle } = match admit(lua, body)? {
        Ok(admitted) => admitted,
        Err(cancelled) => return Ok(cancelled),
    };
    resume(lua, &shared, managed, args, None);
    ensure_driven(lua, &shared);
    Ok(handle)
}

/// Queue `body` to run, called with `args`, at the back of the FIFO: after the code that is running now reaches a
/// wait or ends, and after the threads queued before it have each had their turn.
///
/// # Errors
/// As [`spawn`].
pub fn defer(lua: &Lua, body: Function, args: MultiValue) -> mlua::Result<TaskHandle> {
    let Admitted { shared, managed, handle } = match admit(lua, body)? {
        Ok(admitted) => admitted,
        Err(cancelled) => return Ok(cancelled),
    };
    shared.queue(Ready::new(managed, args));
    ensure_driven(lua, &shared);
    Ok(handle)
}

/// Run `body`, called with `args`, once `after` has passed.
///
/// # Errors
/// As [`spawn`].
pub fn delay(lua: &Lua, after: Duration, body: Function, args: MultiValue) -> mlua::Result<TaskHandle> {
    let Admitted { shared, managed, handle } = match admit(lua, body)? {
        Ok(admitted) => admitted,
        Err(cancelled) => return Ok(cancelled),
    };
    park_for(&shared, managed, args, after);
    ensure_driven(lua, &shared);
    Ok(handle)
}

#[cfg(test)]
mod tests;
