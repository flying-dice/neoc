//! Moves a Luau function to other threads, as Rust moves a closure into a thread.
//!
//! A Luau VM runs one thing at a time, so a function that a Rust library calls from several threads runs in several
//! VMs. A call takes any that is free; there is one for each processor, and more only where functions keep theirs
//! while they wait for each other. [`Workers`] are those VMs, and [`publish`] offers them to native modules under
//! [`neoc_abi::MOVED`].
//!
//! What the function captured decides whether it can go ([`parcel`]). Luau knows a captured variable that is never
//! assigned again from one that is: the first is a value, and may be copied; the second is a variable that two VMs
//! cannot both have. So the rules are those of a `move` closure that must be `Send` and `Sync`, and what breaks them is
//! refused by the variable's name when the function is moved.
//!
//! A module written in Luau goes along as it is, and does not run again: an object it made that threads may share is one
//! for all VMs. What it keeps in its own variables and tables is each VM's own, as a `thread_local!` is a thread's, and
//! starts as it was when the function was moved. Any other module is required again in each VM. The script's globals go
//! along too. One that cannot raises the reason when it is read, and none can be assigned there.
// the closure functions of cpp/, and the C structs that cross to a module
#![allow(unsafe_code)]

mod parcel;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use mlua::{Function, LightUserData, Lua, Table, Value, ffi};

use parking_lot::{ReentrantMutex, ReentrantMutexGuard};

use parcel::Parcel;

/// What the VMs are made of: the runtime's part.
pub trait Host: Send + Sync + 'static {
    /// Runs `visit`, a thread's stay in one of the VMs, with what the runtime's functions expect of a thread.
    fn during(&self, visit: &mut dyn FnMut()) {
        visit();
    }

    /// A VM that is offered what the script's is.
    ///
    /// # Errors
    /// It cannot be made.
    fn engine(&self) -> mlua::Result<Lua>;
    /// The main function of a chunk, compiled as the script's was, with globals of its own.
    ///
    /// # Errors
    /// The source does not compile.
    fn load(&self, lua: &Lua, source: &[u8], name: &str) -> mlua::Result<Function>;
    /// A function is about to be moved, on the script's own thread.
    fn moving(&self) {}
    /// `lua` is one of the VMs from here on. What the host does in it by itself, it does with [`Inside::run`].
    fn joined(&self, _lua: &Lua, _inside: Inside) {}
}

/// The way into one of the VMs for the host, which no library calls: see [`Host::joined`].
#[derive(Clone)]
pub struct Inside {
    workers: Weak<Workers>,
    at: usize,
}

impl Inside {
    /// Runs `work` in the VM: here if nobody is in it, else on the thread that is, before that leaves. It never waits for
    /// the VM. `work` is dropped if the VM is gone.
    pub fn run(&self, work: impl FnOnce() + Send + 'static) {
        type Work = Box<dyn FnOnce() + Send>;
        unsafe extern "C" fn once(arg: *mut c_void, _: *mut c_void, _: c_int, _: usize) {
            // SAFETY: the box made below, once.
            let work = unsafe { Box::from_raw(arg.cast::<Work>()) };
            // nobody is left to tell, and a panic's message has been printed
            let _done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
        }
        let Some(workers) = self.workers.upgrade() else { return };
        let Ok(vm) = workers.vm(self.at) else { return };
        let arg = Box::into_raw(Box::new(Box::new(work) as Work)).cast();
        locked(&vm.asked).push(Asked(once, arg));
        vm.catch_up(self.at);
    }
}

/// The most VMs there can be. Past that, functions that wait for each other outside Luau can hang.
const MOST: usize = 256;

/// How long a thread waits for a VM when there is one for each processor and all are taken. A function that is only
/// computing is soon done; one that waits for another function's call may be waiting for this one: it gets a VM.
const PATIENCE: std::time::Duration = std::time::Duration::from_millis(10);

/// The VMs of one script, and what is needed to make another.
pub struct Workers {
    host: Arc<dyn Host>,
    vms: Box<[OnceLock<Vm>]>,
    /// How many there are: the first ones of `vms`.
    made: AtomicUsize,
    making: Mutex<()>,
    /// How many there are before a thread waits for one: the processors.
    usual: usize,
    programs: AtomicUsize,
}

/// One VM, which one thread is in at a time: it may enter it again while it is.
struct Vm {
    engine: ReentrantMutex<Engine>,
    /// Programs that are gone, whose functions it still has to let go of.
    gone: Mutex<Vec<usize>>,
    /// What others want done in it: see [`neoc_abi::Moved::later`].
    asked: Mutex<Vec<Asked>>,
}
// SAFETY: a VM and all that is in it is used under its lock, and what only one thread may use is let go of before that
// thread leaves (`neoc_abi::LEAVING`). mlua's `send` says the same of an engine; a build without it (a module's own
// tests) has this.
unsafe impl Send for Vm {}
// SAFETY: as above.
unsafe impl Sync for Vm {}

struct Asked(neoc_abi::Body, *mut c_void);

struct Engine {
    lua: Lua,
    /// Each program's function, as a reference in the VM's registry.
    functions: RefCell<HashMap<usize, i32>>,
    /// The list under [`neoc_abi::LEAVING`].
    leaving: Table,
    /// How many times the thread that is in it has entered it.
    depth: Cell<usize>,
}

/// The workers of a VM: the script's has them for as long as it is there, and one of theirs only knows them.
enum Mine {
    Has(Arc<Workers>),
    Knows(Weak<Workers>),
}

impl Mine {
    fn of(lua: &Lua) -> mlua::Result<(Option<Arc<Workers>>, Weak<Workers>)> {
        match lua.app_data_ref::<Self>().as_deref() {
            Some(Self::Has(workers)) => Ok((Some(workers.clone()), Arc::downgrade(workers))),
            Some(Self::Knows(workers)) => Ok((None, workers.clone())),
            None => Err(mlua::Error::runtime("this VM has no others")),
        }
    }
}

/// The registry key of the source of each chunk a VM has loaded, by its name: a function that is moved is made anew from it.
const SOURCES: &str = "neoc.moved.sources";

/// The registry key of the modules a VM has required: `[module] = { name, chunk that required it, written in Luau }`.
const MODULES: &str = "neoc.moved.modules";

/// A table in the registry, made on first use. Not app data: an embedder may hold its own while a script requires.
fn registered(lua: &Lua, key: &str) -> mlua::Result<Table> {
    if let Some(table) = lua.named_registry_value::<Option<Table>>(key)? {
        return Ok(table);
    }
    let table = lua.create_table()?;
    lua.set_named_registry_value(key, &table)?;
    Ok(table)
}

/// Remembers the source of a chunk that is about to be loaded, so that its functions can be moved.
///
/// # Errors
/// Out of memory.
pub fn keep_source(lua: &Lua, name: &str, source: &[u8]) -> mlua::Result<()> {
    registered(lua, SOURCES)?.raw_set(name, lua.create_string(source)?)
}

/// The source of a chunk, if it was kept.
fn source_of(lua: &Lua, name: &str) -> Option<Arc<[u8]>> {
    let sources = lua.named_registry_value::<Option<Table>>(SOURCES).ok()??;
    let source = sources.raw_get::<Option<mlua::LuaString>>(name).ok()??;
    Some(Arc::from(&*source.as_bytes()))
}

/// Remembers how a module was required, so that a function that captured it can have it in another VM. One that is
/// `written` in Luau is taken along as it is; any other is required there again.
///
/// # Errors
/// Out of memory.
pub fn keep_module(lua: &Lua, module: &Value, name: &str, chunk: &str, written: bool) -> mlua::Result<()> {
    if !matches!(module, Value::Table(_) | Value::Function(_) | Value::UserData(_)) {
        return Ok(());
    }
    let modules = registered(lua, MODULES)?;
    if modules.raw_get::<Value>(module)?.is_nil() {
        let how = lua.create_table()?;
        how.raw_set(1, name)?;
        how.raw_set(2, chunk)?;
        how.raw_set(3, written)?;
        modules.raw_set(module, how)?;
    }
    Ok(())
}

/// Offers `moved` to the native modules of this VM.
///
/// # Errors
/// Out of memory.
pub fn publish(lua: &Lua, host: Arc<dyn Host>) -> mlua::Result<()> {
    let usual = std::thread::available_parallelism().map_or(1, usize::from).min(MOST);
    let vms = std::iter::repeat_with(OnceLock::new).take(MOST).collect();
    let (made, programs) = (AtomicUsize::new(0), AtomicUsize::new(0));
    offer(lua, Mine::Has(Arc::new(Workers { host, vms, made, making: Mutex::new(()), usual, programs })))
}

fn offer(lua: &Lua, mine: Mine) -> mlua::Result<()> {
    lua.set_app_data(mine);
    lua.set_named_registry_value(neoc_abi::FREE, lua.allocates_freely())?;
    lua.set_named_registry_value(neoc_abi::SHARED, parcel::offers(lua)?)?;
    let moved = lua.create_function(|lua, f: Function| {
        let (has, workers) = Mine::of(lua)?;
        let all = workers.upgrade().ok_or_else(|| mlua::Error::runtime(OVER))?;
        if has.is_some() {
            all.host.moving();
        }
        let parcel = Parcel::pack(lua, &f)?;
        let id = all.programs.fetch_add(1, Ordering::Relaxed);
        let data = Arc::into_raw(Arc::new(Program { _has: has, workers, parcel, id })).cast();
        let moved = neoc_abi::Moved { data, clone, drop: release, enter, later };
        // read out by the module within the call it makes, and freed by the collector
        lua.create_any_userdata(Out(moved)).and_then(|out| {
            let at = (&raw const out.borrow::<Out>()?.0).cast_mut().cast::<c_void>();
            Ok((LightUserData(at), out))
        })
    })?;
    lua.set_named_registry_value(neoc_abi::MOVED, moved)
}

const OVER: &str = "the script this function is from has ended";

/// Keeps what is given to a module where it is until the module has read it.
struct Out(neoc_abi::Moved);
// SAFETY: every function in it may be called from any thread, and `data` is an `Arc` of what is `Send` and `Sync`.
unsafe impl Send for Out {}
// SAFETY: as above.
unsafe impl Sync for Out {}

struct Program {
    /// Held by the functions a script moved, for a library may call them after it has ended; not by those that a moved
    /// function moved in turn, which are in the VMs themselves.
    _has: Option<Arc<Workers>>,
    workers: Weak<Workers>,
    parcel: Parcel,
    id: usize,
}

impl Drop for Program {
    fn drop(&mut self) {
        let Some(workers) = self.workers.upgrade() else { return };
        for vm in workers.vms[..workers.made.load(Ordering::Acquire)].iter().filter_map(OnceLock::get) {
            locked(&vm.gone).push(self.id);
        }
    }
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// This thread's number: it looks for a free VM from there, so that it mostly has the same one.
fn mine() -> usize {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    thread_local!(static ME: usize = NEXT.fetch_add(1, Ordering::Relaxed));
    ME.with(|me| *me)
}

type Entered<'a> = ReentrantMutexGuard<'a, Engine>;

impl Workers {
    fn vm(&self, at: usize) -> mlua::Result<&Vm> {
        self.vms.get(at).and_then(OnceLock::get).ok_or_else(|| mlua::Error::runtime("there is no such VM"))
    }

    /// Makes another VM, unless there are more than `known` by now.
    fn make(self: &Arc<Self>, known: usize) -> mlua::Result<()> {
        let _one = locked(&self.making);
        if self.made.load(Ordering::Acquire) > known {
            return Ok(());
        }
        let lua = self.host.engine()?;
        offer(&lua, Mine::Knows(Arc::downgrade(self)))?;
        let leaving = lua.create_table()?;
        lua.set_named_registry_value(neoc_abi::LEAVING, &leaving)?;
        let engine = Engine { lua, functions: RefCell::default(), leaving, depth: Cell::new(0) };
        let vm = Vm { engine: ReentrantMutex::new(engine), gone: Mutex::default(), asked: Mutex::default() };
        let inside = Inside { workers: Arc::downgrade(self), at: known };
        self.host.joined(&vm.engine.lock().lua, inside);
        if self.vms[known].set(vm).is_ok() {
            self.made.store(known + 1, Ordering::Release);
        }
        Ok(())
    }

    /// A VM that nobody else is in.
    fn free(self: &Arc<Self>) -> mlua::Result<(usize, Entered<'_>)> {
        let me = mine();
        loop {
            let made = self.made.load(Ordering::Acquire);
            for n in 0..made {
                let at = (me + n) % made;
                if let Some(inside) = self.vm(at)?.engine.try_lock() {
                    return Ok((at, inside));
                }
            }
            if made >= self.usual {
                let (at, vm) = (me % made, self.vm(me % made)?);
                if let Some(inside) = vm.engine.try_lock_for(PATIENCE) {
                    return Ok((at, inside));
                }
                if made == MOST {
                    return Ok((at, vm.engine.lock()));
                }
            }
            self.make(made)?;
        }
    }
}

impl Vm {
    /// Runs `body`, then what has to be done before another thread may enter. The caller is in it.
    fn run<R>(&self, at: usize, inside: &Engine, body: impl FnOnce() -> R) -> R {
        inside.depth.set(inside.depth.get() + 1);
        let gave = body();
        if inside.depth.get() == 1 {
            loop {
                let asked = std::mem::take(&mut *locked(&self.asked));
                for Asked(body, arg) in &asked {
                    // SAFETY: the VM is this thread's, `body` leaves its stack as it was, and was given `arg` for one call.
                    let _done: mlua::Result<()> =
                        unsafe { inside.lua.exec_raw((), |state| body(*arg, state.cast(), 0, at)) };
                }
                inside.leave();
                if asked.is_empty() {
                    break;
                }
            }
        }
        inside.depth.set(inside.depth.get() - 1);
        gave
    }

    /// Does what was asked for while someone was in it, if nobody is now.
    fn catch_up(&self, at: usize) {
        while !locked(&self.asked).is_empty() {
            // whoever is in it looks again after leaving
            let Some(inside) = self.engine.try_lock() else { return };
            if inside.depth.get() > 0 {
                return;
            }
            self.run(at, &inside, || ());
        }
    }
}

impl Engine {
    /// Has the modules let go of what only this thread may use.
    fn leave(&self) {
        while self.leaving.raw_len() > 0 {
            let all: Vec<Function> = self.leaving.sequence_values().filter_map(Result::ok).collect();
            if self.leaving.clear().is_err() || all.into_iter().any(|end| end.call::<()>(()).is_err()) {
                // what a thread may not have would go to it
                eprintln!("a native module could not let go of what belongs to one thread");
                std::process::abort();
            }
        }
    }
}

impl Program {
    /// The function in that VM, unpacked there the first time. The VM is locked by the caller.
    fn function(&self, workers: &Workers, vm: &Vm, inside: &Engine) -> mlua::Result<i32> {
        for id in std::mem::take(&mut *locked(&vm.gone)) {
            let reference = inside.functions.borrow_mut().remove(&id);
            if let Some(reference) = reference {
                // SAFETY: the VM is this thread's, and the reference is one `lua_ref` gave below.
                unsafe { inside.lua.exec_raw::<()>((), |state| _ = ffi::lua_unref(state, reference))? };
            }
        }
        if let Some(reference) = inside.functions.borrow().get(&self.id) {
            return Ok(*reference);
        }
        // what a module does as it is required may move functions too
        let function = self.parcel.unpack(&inside.lua, &*workers.host)?;
        let mut reference = 0;
        // SAFETY: the function is the one value on the stack.
        unsafe { inside.lua.exec_raw::<()>(function, |state| reference = ffi::lua_ref(state, -1))? };
        inside.functions.borrow_mut().insert(self.id, reference);
        Ok(reference)
    }

    /// False if another thread is in `vm`.
    fn enter(&self, vm: usize, body: impl FnOnce(*mut ffi::lua_State, i32, usize)) -> mlua::Result<bool> {
        let workers = self.workers.upgrade().ok_or_else(|| mlua::Error::runtime(OVER))?;
        let (at, inside) = if vm == neoc_abi::ANY {
            workers.free()?
        } else {
            let Some(inside) = workers.vm(vm)?.engine.try_lock() else { return Ok(false) };
            (vm, inside)
        };
        let vm = workers.vm(at)?;
        let (mut body, mut ran) = (Some(body), Ok(()));
        workers.host.during(&mut || {
            let Some(body) = body.take() else { return };
            ran = vm.run(at, &inside, || {
                let function = self.function(&workers, vm, &inside)?;
                // SAFETY: the body leaves the stack as it was, and does not raise.
                unsafe { inside.lua.exec_raw::<()>((), |state| body(state, function, at)) }
            });
        });
        drop(inside);
        vm.catch_up(at);
        ran.map(|()| true)
    }

    fn later(&self, vm: usize, asked: Asked) {
        let Some(workers) = self.workers.upgrade() else { return };
        let Ok(at) = workers.vm(vm) else { return };
        locked(&at.asked).push(asked);
        at.catch_up(vm);
    }
}

unsafe extern "C" fn clone(data: *const c_void) -> *const c_void {
    // SAFETY: `data` is from `Arc::into_raw`, and alive while whoever holds it calls this.
    unsafe { Arc::increment_strong_count(data.cast::<Program>()) };
    data
}

unsafe extern "C" fn release(data: *const c_void) {
    // SAFETY: the count its holder has is given back.
    drop(unsafe { Arc::from_raw(data.cast::<Program>()) });
}

unsafe extern "C" fn enter(
    data: *const c_void,
    vm: usize,
    body: neoc_abi::Body,
    told: neoc_abi::Told,
    arg: *mut c_void,
) -> c_int {
    // SAFETY: as in `clone`.
    let program = unsafe { &*data.cast::<Program>() };
    let entered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: `body` is given its own `arg`, once.
        program.enter(vm, |state, function, at| unsafe { body(arg, state.cast(), function, at) })
    }));
    let why = match entered {
        Ok(Ok(true)) => return neoc_abi::ENTERED,
        Ok(Ok(false)) => return neoc_abi::TAKEN,
        Ok(Err(error)) => error.to_string(),
        Err(_) => "the VM could not be entered".to_owned(),
    };
    // SAFETY: as for `body`; the text is alive until it returns.
    unsafe { told(arg, why.as_ptr(), why.len()) };
    neoc_abi::FAILED
}

unsafe extern "C" fn later(data: *const c_void, vm: usize, body: neoc_abi::Body, arg: *mut c_void) {
    // SAFETY: as in `clone`.
    let program = unsafe { &*data.cast::<Program>() };
    let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| program.later(vm, Asked(body, arg))));
    if done.is_err() {
        std::process::abort();
    }
}

#[cfg(test)]
mod tests;
