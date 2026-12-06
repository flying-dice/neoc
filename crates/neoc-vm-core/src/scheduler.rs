//! The scheduler behind `std:task` and `@lute/task`: Lute's run loop (`lute/runtime/src/runtime.cpp`), on tokio.
//!
//! Lute keeps one FIFO of threads that are ready to run (`runningThreads`) and loops: it lets the event loop run, takes
//! in what finished meanwhile (each finished timer or native call puts its thread at the back of the FIFO), then
//! resumes **one** thread from the front until it yields. Here it is the same, with tokio in libuv's place:
//!
//! - **The FIFO** is [`State::ready`]. `task.defer` puts a thread at its back; `task.spawn` resumes one inside the
//!   call instead (until its first yield), as Lute does.
//! - **A thread that waits** in an async host function (`task.wait`, a file read, any `std:*` call that waits) is
//!   *parked*: its future holds a waker of the scheduler's ([`ThreadWaker`]), and when the future can go on the waker
//!   records a continuation; the next step puts the thread at the back of the FIFO and, in its turn, resumes it, which
//!   polls the future to its end inside the thread. A timer (`task.delay`) parks a thread the same way.
//! - **A step** ([`step`]) takes in every continuation, then resumes the thread at the front, and runs while the VM is
//!   locked, so nothing the script does can come between a check and a resume (a task cancelled by the script in the
//!   same breath as its time came never runs).
//! - **A run** ([`Scheduler::run`], what `neoc run` does) puts the main chunk in the FIFO and steps until no work is
//!   left: nothing ready, nothing parked, no live handle ([`Hold`]: an `@lute/fs` watcher). An engine an embedder
//!   drives itself (`exec_async`, as `NeoCloud` and the tests do) gets a loop of its own, started with its first
//!   thread and stopped with its [`Life`]: the script's own code runs where the embedder drives it, its threads here.
//!
//! A thread a script closes (`coroutine.close`) leaves the scheduler: a parked one is dropped (a `std:task` task
//! ends as cancelled), and a queued one is passed over when its turn comes, as Lute passes over a closed thread.
//!
//! A host function that panics inside a thread fails that thread like an error does (see [`crate::panics`]). A task
//! that fails while nothing is waiting for it is said at once where the engine's log lines go, when the embedder took
//! them ([`crate::log_sink`]), else when [`Scheduler::wait_all`] reports.

use std::collections::{HashMap, VecDeque};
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
    /// The failure was said there already: [`Scheduler::wait_all`] does not say it again.
    reported: AtomicBool,
    /// The scheduler the task runs on and its thread's id there: a cancellation tells it to let the thread go.
    entry: Mutex<Option<(Weak<Shared>, u64)>>,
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

    /// Record how the task ended, unless it already has an outcome (it was cancelled first).
    fn complete(&self, outcome: Outcome) {
        let mut guard = self.outcome.lock();
        if guard.is_none() {
            if let (Outcome::Failed(error), Some(sink)) = (&outcome, &self.sink)
                && !self.awaited.load(Ordering::Relaxed)
            {
                self.reported.store(true, Ordering::Relaxed);
                sink("error", &failed_task_line(error));
            }
            *guard = Some(outcome);
            drop(guard);
            self.notify.notify_waiters();
        }
    }

    /// Whether this call was the one that cancelled the task.
    fn cancel(&self) -> bool {
        let mut guard = self.outcome.lock();
        if guard.is_some() {
            return false;
        }
        *guard = Some(Outcome::Cancelled);
        drop(guard);
        self.notify.notify_waiters();
        let entry = self.entry.lock().clone();
        if let Some((shared, id)) = entry
            && let Some(shared) = shared.upgrade()
        {
            shared.push(Continuation::Cancelled { id });
        }
        true
    }

    fn is_finished(&self) -> bool {
        self.outcome.lock().is_some()
    }

    /// Wait until the task has an outcome.
    async fn finished(&self) {
        // the listener is enabled before the outcome is checked, so a notification between the check and the
        // await is not missed
        let notified = self.notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if !self.is_finished() {
            notified.await;
        }
    }

    /// The error of a task that failed and that nobody has awaited.
    fn unobserved_error(&self) -> Option<String> {
        if self.awaited.load(Ordering::Relaxed) || self.reported.load(Ordering::Relaxed) {
            return None;
        }
        match &*self.outcome.lock() {
            Some(Outcome::Failed(error)) => Some(error.clone()),
            _ => None,
        }
    }
}

/// The log line of a thread that failed while nothing waited for it, as `lib:log` writes one (JSON: `level`, `msg`,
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

/// A task a script started with `std:task`. Clones are the same task.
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
            self.inner.finished().await;
            if let Some(outcome) = self.inner.outcome.lock().clone() {
                return outcome;
            }
        }
    }
}

/// What a thread of the scheduler's is to it.
#[derive(Clone)]
enum Kind {
    /// The main chunk of a [`Scheduler::run`].
    Main,
    /// A `std:task` task: how it ends goes to its handle.
    Task(Arc<TaskInner>),
    /// A thread of `@lute/task` (or a callback a native module scheduled): its failure is reported, as Lute's are.
    Lute,
}

/// A thread the scheduler runs. The id names it to its waker, its timer and a cancellation.
#[derive(Clone)]
struct Managed {
    id: u64,
    thread: Thread,
    kind: Kind,
}

impl Managed {
    fn cancelled(&self) -> bool {
        matches!(&self.kind, Kind::Task(task) if task.is_finished())
    }
}

/// A thread in the FIFO, and what it is resumed with.
struct Ready {
    managed: Managed,
    args: MultiValue,
}

/// A thread that waits.
enum Parked {
    /// In an async host function, whose future woke with this generation's waker.
    Native { managed: Managed, generation: u64 },
    /// For its timer (`delay`), then to be resumed with these arguments.
    Timer { managed: Managed, args: MultiValue },
}

impl Parked {
    fn managed(&self) -> &Managed {
        match self {
            Self::Native { managed, .. } | Self::Timer { managed, .. } => managed,
        }
    }
}

/// What builds a callback's arguments once its turn comes (the VM is needed to make Lua values).
type ArgsFn = Box<dyn FnOnce(&Lua) -> mlua::Result<MultiValue> + Send>;

/// Something that happened outside the VM and that the next step takes in (Lute's continuations).
enum Continuation {
    /// A parked thread's future can go on.
    Woken { id: u64, generation: u64 },
    /// A delayed thread's time came.
    Timer { id: u64 },
    /// A task was cancelled: its thread is let go.
    Cancelled { id: u64 },
    /// A native module calls the callback of a [`Hold`] on a thread of its own (Lute's `scheduleLuauCallback`).
    Callback { hold: u64, args: ArgsFn },
}

/// How the main chunk of a [`Scheduler::run`] stands.
enum Main {
    Running,
    Returned,
    Failed(mlua::Error),
}

#[derive(Default)]
struct State {
    next_id: u64,
    next_generation: u64,
    /// Lute's `runningThreads`.
    ready: VecDeque<Ready>,
    continuations: Vec<Continuation>,
    parked: HashMap<u64, Parked>,
    /// The threads being resumed by the scheduler now, innermost last (`spawn` resumes inside a resume).
    stepping: Vec<Managed>,
    /// Live handles: work that may schedule a thread later (a watcher).
    holds: usize,
    /// The callbacks of the live handles, by the handle's id: a callback stays in the VM's threads (a Lua value is
    /// never dropped on a thread of a native module's, where it would wait for the VM).
    callbacks: HashMap<u64, Function>,
    /// Something drives these threads: a [`Scheduler::run`], or the loop of an engine the embedder drives.
    driven: bool,
    main: Option<Main>,
}

/// What the scheduler of an engine shares with the wakers, timers and handles that outlive a call.
struct Shared {
    state: Mutex<State>,
    /// Told whenever a continuation arrives.
    wake: Notify,
    life: Life,
    /// The loop and the timers: what [`Scheduler::wait_all`] aborts.
    handles: Mutex<Pruned<tokio::task::AbortHandle>>,
    /// `std:task` tasks that are running, or that failed and nobody has awaited yet.
    tasks: Mutex<Pruned<Arc<TaskInner>>>,
    /// A thread failed and nothing was waiting for it.
    had_errors: AtomicBool,
    /// The function that runs one step with the VM locked.
    step: OnceLock<Function>,
    /// Luau's own `coroutine.close`, which the scheduler closes a thread with.
    close: OnceLock<Function>,
}

impl Shared {
    fn push(&self, continuation: Continuation) {
        self.state.lock().continuations.push(continuation);
        self.wake.notify_one();
    }

    fn new_id(&self) -> u64 {
        let mut state = self.state.lock();
        state.next_id += 1;
        state.next_id
    }

    fn queue(&self, ready: Ready) {
        self.state.lock().ready.push_back(ready);
        self.wake.notify_one();
    }

    fn keep(&self, handle: tokio::task::AbortHandle) {
        self.handles.lock().push(handle, |handle| !handle.is_finished());
    }

    fn abort_own(&self) {
        for handle in std::mem::take(&mut self.handles.lock().items) {
            handle.abort();
        }
    }
}

/// The waker of a parked thread: a wake is a continuation for that thread, valid while it is parked with this
/// generation (a wake that comes later, or twice, is passed over).
struct ThreadWaker {
    shared: Weak<Shared>,
    id: u64,
    generation: u64,
}

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        if let Some(shared) = self.shared.upgrade() {
            shared.push(Continuation::Woken { id: self.id, generation: self.generation });
        }
    }
}

/// A live handle: while one is held, a [`Scheduler::run`] does not end, as Lute's loop stays alive while libuv has
/// an active handle. Dropping it lets the run end.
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
            shared.wake.notify_one();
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

/// An engine's scheduler (app data, [`install_runtime_state`](crate::install_runtime_state)).
pub struct Scheduler {
    shared: Arc<Shared>,
}

impl Default for Scheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Scheduler {
    fn drop(&mut self) {
        self.shared.abort_own();
    }
}

impl Scheduler {
    /// A scheduler with a registry of its own.
    #[must_use]
    pub fn new() -> Self {
        Self::with_life(Life::new())
    }

    /// A scheduler whose loop and timers register with `life`: shutting the script down stops its threads.
    #[must_use]
    pub fn with_life(life: Life) -> Self {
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
            }),
        }
    }

    /// Run `main` as the main chunk, on the scheduler, until no work is left: Lute's `runToCompletion`. The main
    /// chunk is the first thread in the FIFO; then every thread it starts runs in its turn, and the run ends when
    /// nothing is ready, nothing is parked and no handle is held. It also ends when the engine's [`Life`] is shut down.
    ///
    /// # Errors
    /// What the main chunk raised, at once (the threads still waiting are left as they are); an error of the engine.
    pub async fn run(lua: &Lua, main: Function) -> mlua::Result<()> {
        let shared = shared(lua)?;
        let thread = lua.create_thread(main)?;
        let step = step_function(lua, &shared)?;
        let id = shared.new_id();
        {
            let mut state = shared.state.lock();
            state.driven = true;
            state.main = Some(Main::Running);
            state.ready.push_back(Ready {
                managed: Managed { id, thread, kind: Kind::Main },
                args: MultiValue::new(),
            });
        }
        let closed = shared.life.closed();
        tokio::pin!(closed);
        loop {
            let stepped = panics::caught_sync(|| step.call::<bool>(()))
                .unwrap_or_else(|message| Err(panics::error(&message)))?;
            let main = shared.state.lock().main.take();
            match main {
                Some(Main::Failed(error)) => return Err(error),
                other => shared.state.lock().main = other,
            }
            if stepped {
                tokio::task::yield_now().await;
                continue;
            }
            if !work_left(lua, &shared) {
                return Ok(());
            }
            tokio::select! {
                () = shared.wake.notified() => {}
                () = &mut closed => return Ok(()),
            }
        }
    }

    /// Stop this scheduler's work (its loop and timers; servers, workers and listeners the script started stay up),
    /// then report the `std:task` tasks that failed and that nobody awaited, to stderr. What an embedder that drives
    /// the engine itself calls when the script is done; after [`Scheduler::run`] there is nothing left to stop.
    ///
    /// (Synchronous: a future that held an engine's app data across an `.await` was not `Send`, which the top-level
    /// future of `neoc run` must be.)
    pub fn wait_all(&self) {
        self.shared.abort_own();

        let tasks = std::mem::take(&mut self.shared.tasks.lock().items);
        for error in tasks.iter().filter_map(|task| task.unobserved_error()) {
            self.shared.had_errors.store(true, Ordering::Relaxed);
            eprintln!("error in un-awaited task: {error}");
        }
    }

    /// Whether a thread failed while nothing waited for it: a `std:task` task [`Scheduler::wait_all`] reported, or a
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

/// Make `coroutine.close` tell the scheduler: a thread the script closes leaves it at once (a parked `std:task` task
/// ends as cancelled, and whoever awaits it goes on). Called when the scheduler is installed, before the built-ins
/// are made read-only.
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
    let frozen = coroutine.is_readonly();
    coroutine.set_readonly(false);
    let set = coroutine.raw_set("close", wrapper);
    coroutine.set_readonly(frozen);
    set
}

/// A thread the script closed: if it was parked, it leaves the scheduler (a task ends as cancelled).
fn forget(lua: &Lua, shared: &Shared, thread: &Thread) {
    if thread.status() == ThreadStatus::Resumable {
        return;
    }
    let pointer = thread.to_pointer();
    let gone: Vec<Parked> = {
        let mut state = shared.state.lock();
        let ids: Vec<u64> = state
            .parked
            .iter()
            .filter(|(_, parked)| parked.managed().thread.to_pointer() == pointer)
            .map(|(id, _)| *id)
            .collect();
        ids.into_iter().filter_map(|id| state.parked.remove(&id)).collect()
    };
    for parked in gone {
        ended_unrun(lua, parked.managed());
    }
}

/// A thread that leaves the scheduler without ending: a task's outcome is that it was cancelled.
fn ended_unrun(_lua: &Lua, managed: &Managed) {
    if let Kind::Task(task) = &managed.kind {
        task.complete(Outcome::Cancelled);
    }
}

/// Close `thread` (Luau's `coroutine.close`), as the scheduler lets a cancelled task go. A thread that cannot be
/// closed (it is running) is left: it is let go when it next stops.
fn close(shared: &Shared, thread: &Thread) {
    if thread.status() != ThreadStatus::Resumable {
        return;
    }
    if let Some(close) = shared.close.get() {
        let _ = close.call::<MultiValue>(thread.clone());
    }
}

/// The function that runs one [`step`] with the VM locked (made once per engine).
fn step_function(lua: &Lua, shared: &Arc<Shared>) -> mlua::Result<Function> {
    if let Some(step) = shared.step.get() {
        return Ok(step.clone());
    }
    let weak = Arc::downgrade(shared);
    let step = lua.create_function(move |lua, ()| match weak.upgrade() {
        Some(shared) => step(lua, &shared),
        None => Ok(false),
    })?;
    let _ = shared.step.set(step.clone());
    Ok(step)
}

/// Make sure something drives the threads of `lua`'s scheduler: an engine nothing [`Scheduler::run`]s gets a loop of
/// its own, a task registered with its [`Life`], started once.
///
/// Nothing is started while there is nothing to drive (a task that ended in its first slice), nor outside a tokio
/// runtime (a script run with `exec`): a later call starts the loop once there is work and a runtime.
fn ensure_driven(lua: &Lua, shared: &Arc<Shared>) -> mlua::Result<()> {
    {
        let mut state = shared.state.lock();
        let work = !state.ready.is_empty()
            || !state.parked.is_empty()
            || !state.continuations.is_empty()
            || state.holds > 0;
        if state.driven || !work || tokio::runtime::Handle::try_current().is_err() {
            return Ok(());
        }
        state.driven = true;
    }
    let step = step_function(lua, shared)?;
    let weak_lua = lua.weak();
    let weak = Arc::downgrade(shared);
    let handle = shared.life.spawn(drive(weak_lua, weak, step)).abort_handle();
    shared.keep(handle);
    Ok(())
}

/// The loop of an engine the embedder drives: step while threads are ready, wait for a continuation when none is.
async fn drive(lua: mlua::WeakLua, shared: Weak<Shared>, step: Function) {
    loop {
        let Some(shared) = shared.upgrade() else { return };
        let stepped = {
            if lua.try_upgrade().is_none() {
                return;
            }
            match panics::caught_sync(|| step.call::<bool>(())) {
                Ok(Ok(stepped)) => stepped,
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
            shared.wake.notified().await;
        }
    }
}

/// One turn of Lute's loop, with the VM locked: take in every continuation, then resume the thread at the front of
/// the FIFO. `false` when no thread was ready.
fn step(lua: &Lua, shared: &Arc<Shared>) -> mlua::Result<bool> {
    let continuations = std::mem::take(&mut shared.state.lock().continuations);
    for continuation in continuations {
        take_in(lua, shared, continuation)?;
    }
    let next = shared.state.lock().ready.pop_front();
    let Some(Ready { managed, args }) = next else {
        return Ok(false);
    };
    if managed.cancelled() {
        close(shared, &managed.thread);
        return Ok(true);
    }
    if managed.thread.status() != ThreadStatus::Resumable {
        // closed (or ended) before its turn came: passed over, as Lute passes over a closed thread
        ended_unrun(lua, &managed);
        return Ok(true);
    }
    resume(lua, shared, managed, args);
    Ok(true)
}

fn take_in(lua: &Lua, shared: &Arc<Shared>, continuation: Continuation) -> mlua::Result<()> {
    match continuation {
        Continuation::Woken { id, generation } => {
            let mut state = shared.state.lock();
            if matches!(state.parked.get(&id), Some(Parked::Native { generation: parked, .. }) if *parked == generation)
                && let Some(Parked::Native { managed, .. }) = state.parked.remove(&id)
            {
                state.ready.push_back(Ready { managed, args: MultiValue::new() });
            }
        }
        Continuation::Timer { id } => {
            let mut state = shared.state.lock();
            if matches!(state.parked.get(&id), Some(Parked::Timer { .. }))
                && let Some(Parked::Timer { managed, args }) = state.parked.remove(&id)
            {
                state.ready.push_back(Ready { managed, args });
            }
        }
        Continuation::Cancelled { id } => {
            let parked = shared.state.lock().parked.remove(&id);
            if let Some(parked) = parked {
                close(shared, &parked.managed().thread);
            }
        }
        Continuation::Callback { hold, args } => {
            let callback = shared.state.lock().callbacks.get(&hold).cloned();
            let Some(callback) = callback else {
                return Ok(());
            };
            let thread = lua.create_thread(callback)?;
            let args = args(lua)?;
            let id = shared.new_id();
            shared.queue(Ready { managed: Managed { id, thread, kind: Kind::Lute }, args });
        }
    }
    Ok(())
}

/// Whether a run has anything left to wait for: a thread ready or parked, a continuation, a live handle. A parked
/// thread the script closed meanwhile is dropped here first.
fn work_left(lua: &Lua, shared: &Shared) -> bool {
    let parked: Vec<(u64, Thread)> = shared
        .state
        .lock()
        .parked
        .iter()
        .map(|(id, parked)| (*id, parked.managed().thread.clone()))
        .collect();
    for (id, thread) in parked {
        if thread.status() != ThreadStatus::Resumable {
            let gone = shared.state.lock().parked.remove(&id);
            if let Some(gone) = gone {
                ended_unrun(lua, gone.managed());
            }
        }
    }
    let state = shared.state.lock();
    !state.ready.is_empty() || !state.continuations.is_empty() || !state.parked.is_empty() || state.holds > 0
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
        Ok(Poll::Ready(None)) => Resumed::Dead,
        Ok(Poll::Ready(Some(Err(error)))) => Resumed::Failed(error),
        Ok(Poll::Ready(Some(Ok(values)))) => {
            if thread.status() == ThreadStatus::Resumable {
                Resumed::Yielded
            } else {
                Resumed::Returned(values.into_vec())
            }
        }
    }
}

/// Resume a thread of the scheduler's until it next stops, and settle what it did: park it, end its task, report its
/// failure.
fn resume(lua: &Lua, shared: &Arc<Shared>, managed: Managed, args: MultiValue) {
    let generation = {
        let mut state = shared.state.lock();
        state.next_generation += 1;
        state.stepping.push(managed.clone());
        state.next_generation
    };
    let waker =
        Waker::from(Arc::new(ThreadWaker { shared: Arc::downgrade(shared), id: managed.id, generation }));
    let resumed = poll_once(&managed.thread, args, &waker);
    shared.state.lock().stepping.pop();
    match resumed {
        Resumed::Waiting | Resumed::Yielded if managed.cancelled() => close(shared, &managed.thread),
        Resumed::Waiting => {
            let id = managed.id;
            shared.state.lock().parked.insert(id, Parked::Native { managed, generation });
        }
        Resumed::Yielded => {
            // a `std:task` task that yields by itself (`coroutine.yield`) goes on in its next turn, as it always has;
            // a thread of Lute's waits for whoever made it yield (`deferSelf` queued it already)
            if matches!(managed.kind, Kind::Task(_)) {
                let mut state = shared.state.lock();
                if !state.ready.iter().any(|ready| ready.managed.id == managed.id) {
                    state.ready.push_back(Ready { managed, args: MultiValue::new() });
                    drop(state);
                    shared.wake.notify_one();
                }
            }
        }
        Resumed::Returned(values) => match &managed.kind {
            Kind::Task(task) => task.complete(Outcome::Returned(values)),
            Kind::Main => shared.state.lock().main = Some(Main::Returned),
            Kind::Lute => {}
        },
        Resumed::Failed(error) => match &managed.kind {
            Kind::Task(task) => task.complete(Outcome::Failed(error.to_string())),
            Kind::Main => shared.state.lock().main = Some(Main::Failed(error)),
            Kind::Lute => report(lua, shared, &error),
        },
        Resumed::Dead => ended_unrun(lua, &managed),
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

/// Resume `thread` with `args` now, inside the call, until it first stops: `task.spawn` and `task.resume`. A thread
/// that fails is reported (Lute reports it and goes on); one that waits continues in its turn.
///
/// # Errors
/// The engine has no scheduler.
pub fn resume_now(lua: &Lua, thread: Thread, args: MultiValue) -> mlua::Result<()> {
    let shared = shared(lua)?;
    let id = shared.new_id();
    resume(lua, &shared, Managed { id, thread, kind: Kind::Lute }, args);
    ensure_driven(lua, &shared)
}

/// Put `thread` at the back of the FIFO, to be resumed with `args` in its turn: `task.defer`.
///
/// # Errors
/// The engine has no scheduler.
pub fn defer_thread(lua: &Lua, thread: Thread, args: MultiValue) -> mlua::Result<()> {
    let shared = shared(lua)?;
    let id = shared.new_id();
    shared.queue(Ready { managed: Managed { id, thread, kind: Kind::Lute }, args });
    ensure_driven(lua, &shared)
}

/// Resume `thread` with `args` once `after` has passed (at the back of the FIFO then): `task.delay`.
///
/// # Errors
/// The engine has no scheduler.
pub fn delay_thread(lua: &Lua, after: Duration, thread: Thread, args: MultiValue) -> mlua::Result<()> {
    let shared = shared(lua)?;
    let id = shared.new_id();
    park_for(&shared, Managed { id, thread, kind: Kind::Lute }, args, after);
    ensure_driven(lua, &shared)
}

/// A wait for the scheduler's next turn: pending once, its waker woken at once, so the waiting thread goes to the back
/// of the FIFO behind every thread queued before it, as a libuv timer of no time puts a Lute thread there
/// (`task.wait()`). Unlike tokio's `yield_now`, the wake is not put off until the runtime's task has been polled.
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
    let Ok(shared) = shared(lua) else {
        return false;
    };
    let stepped = shared.state.lock().stepping.last().map(|managed| managed.thread.to_pointer());
    stepped.is_some_and(|stepped| stepped != lua.current_thread().to_pointer())
}

/// Wait for `work` in the calling thread as Lute waits in a coroutine the script resumed itself (inside a scheduler
/// thread, [`nested`], or in the main chunk of an engine the embedder drives): the coroutine yields (nothing) to
/// whoever resumed it, and the scheduler resumes it when `work` can go on, as Lute's loop resumes the thread a
/// finished request belongs to. Call it from the future of an async host function.
///
/// # Errors
/// The engine has no scheduler, or the coroutine cannot yield.
pub async fn wait_yielding<F: Future>(lua: &Lua, work: F) -> mlua::Result<F::Output> {
    let shared = shared(lua)?;
    let mut work = std::pin::pin!(work);
    let thread = lua.current_thread();
    let id = shared.new_id();
    loop {
        let generation = {
            let mut state = shared.state.lock();
            state.next_generation += 1;
            let generation = state.next_generation;
            let managed = Managed { id, thread: thread.clone(), kind: Kind::Lute };
            state.parked.insert(id, Parked::Native { managed, generation });
            generation
        };
        ensure_driven(lua, &shared)?;
        let waker = Waker::from(Arc::new(ThreadWaker { shared: Arc::downgrade(&shared), id, generation }));
        if let Poll::Ready(done) = work.as_mut().poll(&mut Context::from_waker(&waker)) {
            let gone = shared.state.lock().parked.remove(&id);
            drop(gone);
            return Ok(done);
        }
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
    let stepped = shared.state.lock().stepping.last().cloned();
    let managed = match stepped {
        // a coroutine the script resumed itself in the main chunk of an engine the embedder drives
        None if crate::lifecycle::host_resumes(lua) == Some(false) => {
            Managed { id: shared.new_id(), thread: current, kind: Kind::Lute }
        }
        None => return Ok(false),
        Some(stepped) if stepped.thread.to_pointer() == current.to_pointer() => stepped,
        Some(_) => Managed { id: shared.new_id(), thread: current, kind: Kind::Lute },
    };
    shared.queue(Ready { managed, args: MultiValue::new() });
    ensure_driven(lua, &shared)?;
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
    ensure_driven(lua, &shared)?;
    Ok((Hold { shared: Arc::downgrade(&shared), id }, Callbacks { shared: Arc::downgrade(&shared), id }))
}

/// Park `managed` until `after` has passed, then queue it with `args`.
fn park_for(shared: &Arc<Shared>, managed: Managed, args: MultiValue, after: Duration) {
    let id = managed.id;
    shared.state.lock().parked.insert(id, Parked::Timer { managed, args });
    let weak = Arc::downgrade(shared);
    let timer = shared.life.spawn(async move {
        tokio::time::sleep(after).await;
        if let Some(shared) = weak.upgrade() {
            shared.push(Continuation::Timer { id });
        }
    });
    shared.keep(timer.abort_handle());
}

// ---- std:task ----

/// A `std:task` task that is not running yet: the scheduler it joins, its thread and its handle.
struct Admitted {
    shared: Arc<Shared>,
    managed: Managed,
    handle: TaskHandle,
}

/// A `std:task` task that is not running yet; `Err` holds the handle of a task that was cancelled on the spot because
/// the script was shut down.
fn admit(lua: &Lua, body: Function) -> mlua::Result<Result<Admitted, TaskHandle>> {
    let shared = shared(lua)?;
    let inner = Arc::new(TaskInner::new(log_sink(lua)));
    if shared.life.is_closed() {
        inner.complete(Outcome::Cancelled);
        return Ok(Err(TaskHandle { inner }));
    }
    // the task runs in a thread of the host's, which the script holds no handle to
    let thread = lua.create_thread(body)?;
    let id = shared.new_id();
    *inner.entry.lock() = Some((Arc::downgrade(&shared), id));
    shared.tasks.lock().push(inner.clone(), |task| !task.is_finished() || task.unobserved_error().is_some());
    let handle = TaskHandle { inner: inner.clone() };
    Ok(Ok(Admitted { shared, managed: Managed { id, thread, kind: Kind::Task(inner) }, handle }))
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
    resume(lua, &shared, managed, args);
    ensure_driven(lua, &shared)?;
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
    shared.queue(Ready { managed, args });
    ensure_driven(lua, &shared)?;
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
    ensure_driven(lua, &shared)?;
    Ok(handle)
}
