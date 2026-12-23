//! What a script starts, and how its async host functions run.
//!
//! A script can start work that outlives the call that started it: `@neoc/task` coroutines, a `@neoc/http`
//! static server's accept loop and connections, `@neoc/thread` workers, a `@neoc/fs` watcher's operating-system watch, a
//! `@neoc/process` child. **[`Life`]** is the per-VM registry of everything the script spawned. The host calls
//! [`Life::shutdown`] when the script ends or is unloaded: every registered task is aborted (which drops the
//! listeners, pools and Lua threads it held), and nothing registers after that.
//!
//! **Every async host function is a leaf.** It is made by [`async_function`], the only constructor: the
//! [host](crate::host) makes an mlua-ir module's async functions and methods, and its streams' `next` and `items`,
//! with it too (mlua-ir makes none any other way), and clippy's `disallowed-methods` refuses `create_async_function`
//! and `add_async_method` anywhere else in neoc. A leaf that has finished stays finished: a script
//! that resumes a coroutine parked at a host call that already returned gets an error, not a panic from polling a
//! completed future.

/// The stack size of every thread that polls a VM: the runtime's workers and its blocking pool (build the runtime
/// with `.thread_stack_size(VM_THREAD_STACK)`), the thread that `block_on`s the top-level future (run that future on a
/// worker instead, with `tokio::spawn`), and any thread of the embedder's own that calls into Lua. `@neoc/thread`
/// workers need nothing of their own: they are tasks on the embedder's runtime.
///
/// Luau stops a recursion that goes through a C function or a metamethod at 200 C levels with an ordinary error
/// (`C stack overflow`), so a script cannot recurse past that. What the stack must hold is those 200 levels with the
/// host functions in them, and a level through a Rust host function costs more than one through Lua's own. Measured
/// with the abort-regression suite that `1ab24732` folded into the module crates (the smallest thread, in KiB, the
/// child survives on; mlua-sys at `opt-level = 2` in both builds, Apple silicon):
///
/// | recursion through | debug | release |
/// |---|---|---|
/// | `Mutex:with_lock` nested | 4608 | 640 |
/// | `@neoc/test` `describe` nested | 4096 | 640 |
/// | `@neoc/cache` `on_evict` re-entering the cache | 3072 | 768 |
/// | a `@neoc/thread` spawn, or a `@neoc/http` `serve_static`, whose options table recurses | 1024 | 640 |
/// | a `__tostring` that resumes a failing coroutine through mlua | 768 | under 256 |
/// | a `string.gsub` callback | 384 | 384 |
///
/// tokio's default, 2 MiB, holds every release figure (the suite holds a release build to it) and none of the three
/// largest debug ones. 8 MiB holds the worst debug figure with a margin of 1.7. (An async host function that reads
/// a script table inside its future, rather than reading its options first, is a path of this kind:
/// each level stacks a polled future, about 20 KiB in release and 150 KiB in debug.) The stack is reserved address
/// space and committed only as it is touched, so a bigger constant costs a thread nothing it does not use. `neoc run`
/// builds its runtime with it.
pub const VM_THREAD_STACK: usize = 8 * 1024 * 1024;

use std::{
    future::Future,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    task::Poll,
};

use mlua::thread::{ThreadEvent, ThreadTriggers};
use mlua::{FromLuaMulti, Function, IntoLuaMulti, Lua, Table};
use parking_lot::Mutex;
use tokio::{sync::watch, task::AbortHandle};

/// The tasks a script spawned, abortable together. Cheap to clone: every clone is the same registry.
///
/// Aborting is cooperative: a task is stopped at its next `.await`, so a `@neoc/thread` worker in a loop that never
/// yields to the executor (`while true do end`) keeps its VM and a runtime thread after [`Life::shutdown`].
#[derive(Clone)]
pub struct Life {
    inner: Arc<LifeInner>,
}

/// The least a registry holds before it looks for finished entries to drop.
const MIN_PRUNE: usize = 64;

/// A list that drops its dead entries when it has doubled since the last time it did, so adding is O(1) amortised.
pub(crate) struct Pruned<T> {
    pub(crate) items: Vec<T>,
    prune_at: usize,
    /// How many entries the prunes have looked at so far: the work adding has cost, counted for the test that it
    /// stays linear (`spawning_many_live_tasks_is_linear`).
    #[cfg(test)]
    examined: usize,
}

impl<T> Pruned<T> {
    pub(crate) const fn new() -> Self {
        Self {
            items: Vec::new(),
            prune_at: MIN_PRUNE,
            #[cfg(test)]
            examined: 0,
        }
    }

    pub(crate) fn push(&mut self, item: T, alive: impl Fn(&T) -> bool) {
        self.items.push(item);
        if self.items.len() >= self.prune_at {
            #[cfg(test)]
            {
                self.examined += self.items.len();
            }
            self.items.retain(alive);
            self.prune_at = (self.items.len() * 2).max(MIN_PRUNE);
        }
    }
}

/// What runs when a registry stops its background work or shuts down.
struct Release {
    /// Is there still something to release? (A release for an object the script has dropped is not kept.)
    alive: Box<dyn Fn() -> bool + Send>,
    run: Box<dyn FnOnce() + Send>,
}

struct LifeInner {
    closed: AtomicBool,
    tasks: Mutex<Pruned<AbortHandle>>,
    releases: Mutex<Pruned<Release>>,
    closed_tx: watch::Sender<bool>,
    /// Counts [`Life::stop_background`] calls (a shutdown is one).
    stopped_tx: watch::Sender<u64>,
}

impl Default for Life {
    fn default() -> Self {
        Self::new()
    }
}

impl Life {
    #[must_use]
    pub fn new() -> Self {
        let (closed_tx, _) = watch::channel(false);
        let (stopped_tx, _) = watch::channel(0);
        Self {
            inner: Arc::new(LifeInner {
                closed: AtomicBool::new(false),
                tasks: Mutex::new(Pruned::new()),
                releases: Mutex::new(Pruned::new()),
                closed_tx,
                stopped_tx,
            }),
        }
    }

    /// The registry of this engine (made on first use). Workers a script starts share their parent's.
    #[must_use]
    pub fn of(lua: &Lua) -> Self {
        if let Some(life) = lua.app_data_ref::<Self>() {
            return life.clone();
        }
        let life = Self::new();
        lua.set_app_data(life.clone());
        life
    }

    /// Adopt `life` as this engine's registry (a worker joins the registry of the script that started it).
    pub(crate) fn adopt(lua: &Lua, life: Self) {
        lua.set_app_data(life);
        // the engine is being set up: every coroutine the host resumes from now on is recorded, the main chunk's
        // first
        record_host_threads(lua);
    }

    /// Spawn on the current tokio runtime and register the task. After [`Life::shutdown`] the task is
    /// aborted at once, so a loop that keeps spawning cannot outlive the script.
    pub fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        let handle = tokio::spawn(future);
        let abort = handle.abort_handle();
        let mut tasks = self.inner.tasks.lock();
        if self.inner.closed.load(Ordering::SeqCst) {
            abort.abort();
        } else {
            tasks.push(abort, |t| !t.is_finished());
        }
        handle
    }

    /// Run `release` when [`Life::shutdown`] or [`Life::stop_background`] runs (at once when the registry is
    /// already shut down), for what the script owns through `owner` (a listener's socket) that dropping the tasks
    /// does not free: `release` gets the owner if it is still alive then, and the registry keeps no more than a weak
    /// reference, so a script that binds and drops listeners in a loop does not grow it.
    pub fn on_shutdown_with<T: Send + Sync + 'static>(
        &self,
        owner: &Arc<T>,
        release: impl FnOnce(Arc<T>) + Send + 'static,
    ) {
        let weak = Arc::downgrade(owner);
        let alive = weak.clone();
        self.register(Release {
            alive: Box::new(move || alive.strong_count() > 0),
            run: Box::new(move || {
                if let Some(owner) = weak.upgrade() {
                    release(owner);
                }
            }),
        });
    }

    fn register(&self, release: Release) {
        let mut releases = self.inner.releases.lock();
        if self.inner.closed.load(Ordering::SeqCst) {
            drop(releases);
            (release.run)();
        } else {
            releases.push(release, |r| (r.alive)());
        }
    }

    /// Abort everything registered and run the releases, but stay open: the script keeps running and may start
    /// new work. A replacement version that wants the old one's port is loaded after this. That covers what the
    /// script started (tasks, workers, `@neoc/net` listeners, `@neoc/fs` watchers) and a
    /// `@neoc/http` static server it is blocked in (see [`Life::stopped`]).
    pub fn stop_background(&self) {
        let (tasks, releases) = {
            let mut tasks = self.inner.tasks.lock();
            let mut releases = self.inner.releases.lock();
            (std::mem::take(&mut tasks.items), std::mem::take(&mut releases.items))
        };
        for task in tasks {
            task.abort();
        }
        for release in releases {
            (release.run)();
        }
        self.inner.stopped_tx.send_modify(|stops| *stops += 1);
    }

    /// Abort everything registered, run the releases and refuse anything new. Idempotent.
    pub fn shutdown(&self) {
        {
            let _tasks = self.inner.tasks.lock();
            let _releases = self.inner.releases.lock();
            self.inner.closed.store(true, Ordering::SeqCst);
        }
        self.stop_background();
        self.inner.closed_tx.send_replace(true);
    }

    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.inner.closed.load(Ordering::SeqCst)
    }

    /// Resolves when [`Life::shutdown`] has run.
    pub async fn closed(&self) {
        let mut rx = self.inner.closed_tx.subscribe();
        // an error means the sender is gone: this registry is being dropped, which is a close too
        let _ = rx.wait_for(|closed| *closed).await;
    }

    /// A future that resolves at the next [`Life::stop_background`] (or [`Life::shutdown`]), counted from now:
    /// for a call that blocks in work the registry cannot abort because it is the call itself (`serve_static`).
    pub fn stopped(&self) -> impl Future<Output = ()> + Send + 'static {
        let mut rx = self.inner.stopped_tx.subscribe();
        async move {
            let _ = rx.changed().await;
        }
    }
}

/// How an async host function relates to the script's turn in the VM: what the module that declares it says it does
/// (`#[host("...")]`, see [`crate::host`]). A host function that runs in a VM of its own, as every neoc and `NeoCloud`
/// engine is, needs nothing from its role to run: the VM's own lock serialises the script, and a function that waits
/// lets the other tasks run meanwhile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// It uses the VM before it does anything else.
    Vm,
    /// It waits for something that does not use the VM (a socket, a worker).
    Wait,
    /// A [`Role::Wait`] whose whole body is a timer (`task.wait`, a `@neoc/time` sleep).
    Timer,
    /// It does both in turns, and marks its waits with [`idle`] (`Mutex:with_lock` waits for the lock, then runs Lua).
    Mixed,
}

/// Wait for `future`, which does not use the VM: the mark of a wait inside a [`Role::Mixed`] body.
///
/// # Errors
/// None today: the `Result` keeps the callers' shape for a wait that may be refused.
pub async fn idle<F: Future>(future: F) -> mlua::Result<F::Output> {
    Ok(future.await)
}

/// The body of a host call in flight, which the scheduler can let go of: when the call's thread is closed or its task
/// cancelled, the body is dropped at once (a child process is killed, a request closed), not when the collector
/// gets to the thread.
struct InFlight<R>(Mutex<Option<Body<R>>>);

/// An async host function's body.
type Body<R> = Pin<Box<dyn Future<Output = mlua::Result<R>> + Send>>;

impl<R> InFlight<R> {
    fn poll(&self, cx: &mut std::task::Context<'_>) -> Poll<mlua::Result<R>> {
        let mut body = self.0.lock();
        let Some(future) = body.as_mut() else {
            return Poll::Ready(Err(mlua::Error::runtime(
                "this host call was let go: its thread was closed or its task cancelled",
            )));
        };
        let polled = future.as_mut().poll(cx);
        if polled.is_ready() {
            *body = None;
        }
        polled
    }
}

/// A host call that a library's call goes on with ([`wait_driven`](crate::moved::wait_driven)), and what it came to.
struct Lent<R> {
    call: Arc<InFlight<R>>,
    gave: Mutex<Option<mlua::Result<R>>>,
    /// The script's: a library polls on a thread of its own.
    runtime: tokio::runtime::Handle,
}

impl<R: Send> crate::moved::Going for Lent<R> {
    fn poll(&self, cx: &mut std::task::Context<'_>) -> bool {
        let _in = self.runtime.enter();
        let Poll::Ready(gave) = self.call.poll(cx) else { return false };
        *self.gave.lock() = Some(gave);
        true
    }
    fn release(&self) {
        crate::scheduler::Release::release(&*self.call);
    }
}

impl<R> crate::scheduler::Release for InFlight<R> {
    fn release(&self) {
        let body = self.0.lock().take();
        drop(body);
    }
}

/// How far a leaf has got.
enum Stage<R> {
    /// Not polled yet.
    First,
    /// Polled in the future of the call: whoever resumes its thread polls it.
    Direct,
    /// It yields to its resumer. Its thread is a coroutine the script resumed itself, and the scheduler resumes it
    /// ([`wait_yielding`](crate::scheduler::wait_yielding)); or one that a library's call resumes, which goes on with it
    /// ([`wait_driven`](crate::moved::wait_driven)).
    Yielding(Pin<Box<dyn Future<Output = mlua::Result<mlua::Result<R>>> + Send>>),
    Done,
}

/// Whether the thread polling a host call in `lua` waits by yielding to its resumer, as Lute's coroutines do: a
/// coroutine the script resumed itself inside a thread the scheduler runs, or, at the call (`check_host`), in an
/// engine whose main chunk the embedder drives.
///
/// The thread the scheduler is resuming now is one the host resumes, so it polls its call itself, and the record of
/// the host's threads ([`host_resumes`], a Lua call) is asked only when the scheduler is resuming no thread: it was
/// asked on every async call a scheduler thread made, the larger part of a `@neoc/task` `Task:await` that answers at
/// once (NEOC-711).
fn waits_yielding(lua: &Lua, check_host: bool) -> bool {
    match crate::scheduler::stepped(lua) {
        Some(nested) => nested,
        None => check_host && host_resumes(lua) == Some(false) && crate::scheduler::installed(lua),
    }
}

/// Run an async host function's body as a leaf, the one way each runs:
/// - once it has finished, polling it again is an error (a script resumed a coroutine parked at a host call that
///   already returned), not a resumed completed future, which would panic;
/// - in a coroutine the script resumed itself, the call yields that coroutine to its resumer and the scheduler resumes
///   it when the body can go on, as Lute's loop does; checked at each poll, so a scheduler thread the script resumes
///   itself (`coroutine.resume` of a task) waits that way from then on. `lua` is the engine the function was made in;
/// - the scheduler can let go of the body ([`InFlight`]) when the call's thread leaves it.
pub(crate) fn leaf<R: Send + 'static>(
    _role: Role,
    lua: mlua::WeakLua,
    body: impl Future<Output = mlua::Result<R>> + Send + 'static,
) -> impl Future<Output = mlua::Result<R>> + Send + 'static {
    let call: Arc<InFlight<R>> = Arc::new(InFlight(Mutex::new(Some(Box::pin(body)))));
    let mut stage = Stage::First;
    std::future::poll_fn(move |cx| {
        loop {
            match &mut stage {
                Stage::Done => {
                    return Poll::Ready(Err(mlua::Error::runtime(
                        "this host call has already returned: the coroutine waiting at it was resumed again",
                    )));
                }
                Stage::Yielding(waiting) => {
                    let Poll::Ready(done) = waiting.as_mut().poll(cx) else { return Poll::Pending };
                    stage = Stage::Done;
                    return Poll::Ready(done.and_then(|done| done));
                }
                Stage::First | Stage::Direct => {
                    let first = matches!(stage, Stage::First);
                    stage = Stage::Direct;
                    let engine = lua.try_upgrade();
                    if first
                        && let Some(engine) = &engine
                        && let Some(home) = crate::moved::driven(engine)
                    {
                        let runtime = home.runtime.clone();
                        let lent = Arc::new(Lent { call: call.clone(), gave: Mutex::new(None), runtime });
                        let wait = crate::moved::wait_driven(engine.clone(), home, lent.clone());
                        stage = Stage::Yielding(Box::pin(async move {
                            wait.await?;
                            let gave = lent.gave.lock().take();
                            Ok(gave.unwrap_or_else(|| Err(mlua::Error::runtime("the call was let go of"))))
                        }));
                        continue;
                    }
                    if let Some(engine) = &engine
                        && waits_yielding(engine, first)
                    {
                        let polled = call.clone();
                        let work = std::future::poll_fn(move |cx| polled.poll(cx));
                        let release: Arc<dyn crate::scheduler::Release> = call.clone();
                        stage = Stage::Yielding(Box::pin(crate::scheduler::wait_yielding(
                            engine.clone(),
                            work,
                            Some(release),
                        )));
                        continue;
                    }
                    let polled = call.poll(cx);
                    if polled.is_ready() {
                        stage = Stage::Done;
                    } else if let Some(engine) = &engine {
                        crate::scheduler::note_pending(engine, call.clone());
                    }
                    return polled;
                }
            }
        }
    })
}

/// The one way to make an async host function (a Lua function whose work is a future): every call is a leaf (see the
/// module docs). Use this, not `Lua::create_async_function`.
///
/// `f` only builds the future; whatever it does before returning runs in the call that invoked the function.
///
/// The function yields with the engine's own `coroutine.yield` (the scheduler's `on_refusable_yield`): mlua takes
/// `coroutine.yield` from the globals as it makes it, so a script that set `coroutine = {}` before a module it
/// requires made its async functions would otherwise leave that module unable to load. Where the script may not yield, the call fails as Lute's does, and what
/// it went pending on is let go of at once, not when the collector frees it.
///
/// # Errors
/// mlua could not create the function.
pub fn async_function<A, R, F, Fut>(lua: &Lua, role: Role, f: F) -> mlua::Result<Function>
where
    A: FromLuaMulti,
    R: IntoLuaMulti + Send + 'static,
    F: Fn(Lua, A) -> Fut + Send + 'static,
    Fut: Future<Output = mlua::Result<R>> + Send + 'static,
{
    crate::scheduler::on_refusable_yield(lua, || {
        #[allow(clippy::disallowed_methods)] // the one place
        lua.create_async_function(move |lua, args| {
            let weak = lua.weak();
            leaf(role, weak, f(lua, args))
        })
    })
}

/// The coroutines the host resumes ([`record_host_threads`]), kept with the engine, and Luau's own
/// `coroutine.running`, which names the thread that is running (`Lua::current_thread` names the thread that started
/// an mlua async call instead of the one mlua made for it).
struct HostThreads(Table, Function);

/// Records, from now on, the coroutines the host resumes, as the keys of a table whose keys are weak: those mlua
/// resumes for it (`Thread::resume`, and the async calls that drive a coroutine: the main chunk, a scheduler thread, a
/// `@neoc/thread` worker). A coroutine the script resumes itself (`coroutine.resume`, `coroutine.wrap`) is not one.
/// [`host_resumes`] answers from the record; [`lute::async_function`](crate::lute::async_function) asks it how a call
/// that waits should wait.
///
/// The record is made with the engine's thread event callback (`Lua::set_thread_event_callback`, which fires before
/// mlua resumes a thread and never for a `coroutine.resume` in Luau). This is its only user: nothing else in the
/// runtime sets that callback, of which an engine has one. [`Life::adopt`] starts the record as the engine is set up;
/// an engine set up without it (a bare `Lua`) starts it on first use, and a coroutine the host resumed before then is
/// recorded at its next resume. Nothing is recorded when the engine cannot allocate the table, or while its app data
/// is borrowed: [`host_resumes`] then knows nothing.
pub(crate) fn record_host_threads(lua: &Lua) {
    if lua.app_data_ref::<HostThreads>().is_some() {
        return;
    }
    let made = (|| -> mlua::Result<(Table, Function)> {
        let threads = lua.create_table()?;
        let weak = lua.create_table()?;
        weak.raw_set("__mode", "k")?;
        threads.set_metatable(Some(weak))?;
        let running = crate::engine::built_ins(lua)?.get::<Table>("coroutine")?.get::<Function>("running")?;
        Ok((threads, running))
    })();
    let Ok((threads, running)) = made else { return };
    if lua.try_set_app_data(HostThreads(threads.clone(), running)).is_err() {
        return;
    }
    lua.set_thread_event_callback(ThreadTriggers::ON_RESUME, move |_, event| {
        if let ThreadEvent::Resume(thread) = event {
            // a record that cannot be made (out of memory) leaves the coroutine unrecorded
            let _ = threads.raw_set(thread, true);
        }
        Ok(())
    });
}

#[cfg(test)]
thread_local! {
    /// Tests only: how many times [`host_resumes`] was asked on this OS thread.
    pub(crate) static HOST_RESUMES_ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Whether the host resumes the thread that is running now ([`record_host_threads`]): `Some(true)` for one it has
/// resumed, `Some(false)` for one it never has (a coroutine the script resumes itself), `None` when the engine keeps
/// no record. Call it from a host function, as the script calls it.
#[must_use]
pub fn host_resumes(lua: &Lua) -> Option<bool> {
    #[cfg(test)]
    HOST_RESUMES_ASKED.with(|asked| asked.set(asked.get() + 1));
    let (threads, running) =
        lua.app_data_ref::<HostThreads>().map(|host| (host.0.clone(), host.1.clone()))?;
    let Ok(Some(thread)) = running.call::<Option<mlua::Thread>>(()) else {
        return Some(false);
    };
    Some(threads.raw_get::<Option<bool>>(thread).ok().flatten().unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::task::Context;
    use std::time::Duration;

    fn poll_once<F: Future + Unpin>(future: &mut F) -> Poll<F::Output> {
        let waker = futures::task::noop_waker();
        Pin::new(future).poll(&mut Context::from_waker(&waker))
    }

    /// The registry drops its finished tasks and the releases of what the script dropped as it goes, in amortised
    /// O(1) per spawn: a script that spawns and finishes tasks (or binds and drops listeners) for ever does not
    /// grow it, and spawning is not a walk over every live task.
    #[tokio::test]
    async fn the_registry_forgets_what_finished_and_what_was_dropped() {
        let life = Life::new();
        for _ in 0..5000 {
            life.spawn(async {}).await.unwrap();
        }
        let held = life.inner.tasks.lock().items.len();
        assert!(held <= 2 * MIN_PRUNE, "{held} finished tasks are still held");

        for _ in 0..5000 {
            let owner = Arc::new(());
            life.on_shutdown_with(&owner, |_| {});
        }
        let kept = life.inner.releases.lock().items.len();
        assert!(kept <= 2 * MIN_PRUNE, "{kept} releases of dropped owners are still held");

        // an owner that is alive when the registry shuts down is released with it; one that is gone is not
        let released = Arc::new(AtomicUsize::new(0));
        let alive = Arc::new(());
        let counter = released.clone();
        life.on_shutdown_with(&alive, move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        let gone = Arc::new(());
        let counter = released.clone();
        life.on_shutdown_with(&gone, move |_| {
            counter.fetch_add(10, Ordering::SeqCst);
        });
        drop(gone);
        life.shutdown();
        assert_eq!(released.load(Ordering::SeqCst), 1);
        // after the shutdown a release for a live owner runs at once
        let counter = released.clone();
        life.on_shutdown_with(&alive, move |_| {
            counter.fetch_add(100, Ordering::SeqCst);
        });
        assert_eq!(released.load(Ordering::SeqCst), 101);
    }

    /// Spawning does not slow down with the number of live tasks (it once scanned them all each time). The registry
    /// counts the entries its prunes look at: spawning n live tasks looks at fewer than 2n in all (each prune of k
    /// live entries waits for k more spawns), where a scan per spawn would look at about n²/2. Counted, not timed, so
    /// a loaded machine cannot fail it.
    #[tokio::test]
    async fn spawning_many_live_tasks_is_linear() {
        let life = Life::new();
        let n = 10_000;
        for _ in 0..n {
            life.spawn(std::future::pending::<()>());
        }
        let (held, examined) = {
            let tasks = life.inner.tasks.lock();
            (tasks.items.len(), tasks.examined)
        };
        life.shutdown();
        assert_eq!(held, n, "every live task is held");
        assert!(examined < 2 * n, "spawning {n} live tasks looked at {examined} entries");
    }

    #[tokio::test]
    async fn spawned_tasks_are_aborted_at_shutdown_and_later_spawns_never_run() {
        let life = Life::new();
        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        let task = life.spawn(async move {
            let _tx = tx; // dropped when the task is dropped
            std::future::pending::<()>().await;
        });
        life.shutdown();
        assert!(task.await.expect_err("aborted").is_cancelled());
        assert!(rx.await.is_err(), "the aborted task's state was dropped");

        let late = life.spawn(std::future::pending::<()>());
        assert!(late.await.expect_err("aborted at once").is_cancelled());
        let released = Arc::new(AtomicBool::new(false));
        let flag = released.clone();
        let owner = Arc::new(());
        life.on_shutdown_with(&owner, move |_| flag.store(true, Ordering::SeqCst));
        assert!(released.load(Ordering::SeqCst), "a release registered after shutdown runs at once");
        tokio::time::timeout(Duration::from_secs(1), life.closed()).await.expect("closed resolves");
    }

    /// A leaf that has finished is over: polling it again (a script resumed a coroutine parked at a host call that
    /// already returned) is an error, not a resumed completed future.
    #[tokio::test]
    async fn a_finished_leaf_polled_again_is_an_error_not_a_panic() {
        let lua = Lua::new();
        let mut once = Box::pin(leaf(Role::Mixed, lua.weak(), async { Ok(7) }));
        assert!(matches!(poll_once(&mut once), Poll::Ready(Ok(7))));
        let Poll::Ready(again) = poll_once(&mut once) else { panic!("over") };
        assert!(again.unwrap_err().to_string().contains("already returned"));
    }

    #[tokio::test]
    async fn idle_is_a_plain_wait() {
        assert_eq!(idle(async { 7 }).await.expect("idle"), 7);
    }

    /// An async function made after the script shadowed or replaced `coroutine` (mlua reads `coroutine.yield` from the
    /// globals as it makes one) is made, and waits, on the engine's own built-ins: in an engine whose built-ins are
    /// read-only, where the script's global shadows them, and in one whose built-ins stay writable, where the script
    /// replaced them.
    #[tokio::test]
    async fn an_async_function_made_after_the_script_replaced_coroutine_works() {
        for read_only in [true, false] {
            let lua = crate::engine::make_bare_engine().expect("engine");
            if read_only {
                crate::engine::make_read_only(&lua).expect("read-only");
            }
            let make = lua
                .create_function(|lua, ()| {
                    async_function(lua, Role::Timer, |_, n: i64| async move {
                        tokio::task::yield_now().await;
                        Ok(n * 2)
                    })
                })
                .expect("make");
            lua.globals().set("make", make).expect("global");
            let doubled: i64 = lua
                .load("coroutine = {} return make()(21)")
                .set_name("@main.luau")
                .eval_async()
                .await
                .unwrap_or_else(|error| panic!("read-only {read_only}: {error}"));
            assert_eq!(doubled, 42, "read-only {read_only}");
        }
    }
}
