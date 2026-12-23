//! One way to wait, wherever the call is made: with the module's side of it (`neoc_module`) and threads that know nothing
//! of neoc's runtime, as a library's are.

use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use mlua::{Function, Lua, MultiValue, UserData, UserDataMethods, Value};
use neoc_module::moved::Moved;
use neoc_module::wait::{Awaited, awaits};

use crate::PackageConfig;
use crate::lifecycle::{Life, Role, async_function};
use crate::scheduler::Scheduler;

/// Ready for everyone once `of` have come.
#[derive(Default)]
struct Gate {
    of: usize,
    here: Mutex<Vec<Waker>>,
    came: AtomicUsize,
}

impl Gate {
    fn come(&self) {
        self.came.fetch_add(1, Ordering::SeqCst);
        for waker in self.here.lock().unwrap().drain(..) {
            waker.wake();
        }
    }
}

/// One wait at a gate.
struct Coming(Arc<Gate>, Mutex<bool>);

impl UserData for Coming {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_function("await", |lua, coming: mlua::AnyUserData| {
            awaits::<Coming>(lua)?.call::<MultiValue>(coming)
        });
    }
}

impl Awaited for Coming {
    fn begin(&self) -> mlua::Result<()> {
        if std::mem::replace(&mut *self.1.lock().unwrap(), true) {
            return Err(mlua::Error::runtime("already waited for"));
        }
        self.0.come();
        Ok(())
    }
    fn poll(&self, _: &Lua, cx: &mut Context<'_>, out: &mlua_ir::Out<'_>) -> Poll<mlua::Result<i32>> {
        let mut here = self.0.here.lock().unwrap();
        let came = self.0.came.load(Ordering::SeqCst);
        if came >= self.0.of {
            return Poll::Ready(out.string(b"open").map(|()| 1));
        }
        here.push(cx.waker().clone());
        Poll::Pending
    }
    fn end(&self, _: &Lua) -> mlua::Result<()> {
        Ok(())
    }
}

/// What the script and its threads are offered.
#[derive(Clone)]
struct Offer {
    gates: Arc<Vec<Arc<Gate>>>,
    /// The script's modules.
    files: Arc<Vec<(String, Vec<u8>)>>,
    /// How many shelves were made.
    shelves: Arc<AtomicUsize>,
    tell: mpsc::Sender<String>,
}

/// An object that threads share.
#[derive(Clone, Default)]
struct Shelf(Arc<Mutex<std::collections::BTreeMap<String, i64>>>);

impl UserData for Shelf {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("put", |_, shelf, (name, n): (String, i64)| {
            shelf.0.lock().unwrap().insert(name, n);
            Ok(())
        });
        methods.add_method("get", |_, shelf, name: String| Ok(shelf.0.lock().unwrap().get(&name).copied()));
        methods.add_method("__share", |lua, shelf, ()| {
            let shelf = shelf.clone();
            neoc_module::moved::share(lua, move |lua| lua.create_userdata(shelf.clone()).map(Value::UserData))
        });
    }
}

/// An object for one thread.
struct Note;
impl UserData for Note {}

fn engine(life: Life, offer: &Offer) -> mlua::Result<Lua> {
    let lua = crate::engine::make_bare_engine()?;
    crate::engine::install_runtime_state(&lua, life)?;
    lua.set_compiler(mlua::chunk::Compiler::new().set_debug_level(2));
    let files = crate::resolve::MemorySource::new(offer.files.iter().cloned());
    crate::package::install(&lua, &PackageConfig::default().reading(Arc::new(files)))?;
    let shelves = offer.shelves.clone();
    let shelf = lua.create_function(move |lua, ()| {
        shelves.fetch_add(1, Ordering::SeqCst);
        lua.create_userdata(Shelf::default())
    })?;
    lua.globals().set("shelf", shelf)?;
    lua.globals().set("note", lua.create_function(|lua, ()| lua.create_userdata(Note))?)?;
    let gates = offer.gates.clone();
    // `wait(n)`: the function that waits, given its object, so that no Rust call is between it and the script
    let at = lua.create_function(move |lua, n: usize| {
        let coming = lua.create_userdata(Coming(gates[n].clone(), Mutex::new(false)))?;
        Ok((awaits::<Coming>(lua)?, coming))
    })?;
    lua.globals().set("at", at)?;
    lua.load("function wait(n) local await, coming = at(n); return await(coming) end").exec()?;
    let tell = offer.tell.clone();
    let tell = lua.create_function(move |_, text: String| Ok(tell.send(text).is_ok()))?;
    lua.globals().set("tell", tell)?;
    let nap = async_function(&lua, Role::Timer, |_, ms: u64| async move {
        tokio::time::sleep(Duration::from_millis(ms)).await;
        Ok(ms)
    })?;
    lua.globals().set("nap", nap)?;
    let again = offer.clone();
    crate::engine::set_worker_engine(&lua, Arc::new(move |life| engine(life, &again)));
    super::publish(&lua)?;
    Ok(lua)
}

struct Script {
    lua: Lua,
    offer: Offer,
    told: mpsc::Receiver<String>,
}

/// Gates that open for one, two and three.
fn script() -> Script {
    script_with(&[])
}

fn script_with(files: &[(&str, &str)]) -> Script {
    let files = files.iter().map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec())).collect();
    let gates = (0..=3).map(|of| Arc::new(Gate { of, ..Gate::default() })).collect();
    let (tell, told) = mpsc::channel();
    let offer = Offer { gates: Arc::new(gates), files: Arc::new(files), shelves: Arc::default(), tell };
    Script { lua: engine(Life::new(), &offer).unwrap(), offer, told }
}

impl Script {
    fn load(&self, source: &str) -> Function {
        crate::keep_source(&self.lua, "@main.luau", source.as_bytes()).unwrap();
        self.lua.load(source).set_name("@main.luau").into_function().unwrap()
    }
    fn moved(&self, source: &str) -> Moved {
        let made: Function = self.load(source).call(()).unwrap();
        Moved::new(&self.lua, &made).unwrap()
    }
    fn told(&self) -> String {
        self.told.recv_timeout(Duration::from_secs(5)).expect("the script goes on")
    }
}

/// Runs a future on this thread, as a library with a runtime of its own does.
fn block_on<F: Future>(future: F) -> F::Output {
    struct Thread(std::thread::Thread);
    impl std::task::Wake for Thread {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Thread(std::thread::current())));
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(gave) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
            return gave;
        }
        std::thread::park_timeout(Duration::from_secs(5));
    }
}

/// Calls it on a thread of its own.
fn on_a_thread(moved: &Moved) -> mlua::Result<String> {
    let moved = moved.clone();
    std::thread::spawn(move || {
        block_on(moved.call(
            |_| Ok(MultiValue::new()),
            |lua, gave| match gave.into_iter().next().unwrap_or(Value::Nil) {
                Value::String(text) => Ok(text.to_string_lossy()),
                other => Ok(lua.coerce_string(other)?.map_or("nothing".to_owned(), |s| s.to_string_lossy())),
            },
        ))
    })
    .join()
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn coroutines_of_the_main_script_wait_at_the_same_time() {
    let script = script();
    // each needs the other two to have come: one that held the thread would wait for ever
    let main = script.load(
        "for i = 1, 2 do coroutine.resume(coroutine.create(function() tell(wait(3) .. i) end)) end
        tell(wait(3) .. 3)",
    );
    let run = Scheduler::run(&script.lua, main);
    tokio::time::timeout(Duration::from_secs(5), run).await.expect("nothing holds the thread").unwrap();
    let mut said: Vec<String> = (0..3).map(|_| script.told()).collect();
    said.sort();
    assert_eq!(said, ["open1", "open2", "open3"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_function_a_library_calls_gives_its_thread_back() {
    let script = script();
    let moved = script.moved("return function() return wait(3) end");
    let (one, two, three) =
        (|_: &Lua| Ok(MultiValue::new()), |_: &Lua| Ok(MultiValue::new()), |_: &Lua| Ok(MultiValue::new()));
    let take = |_: &Lua, gave: MultiValue| Ok(gave.len());
    let calls = (moved.call(one, take), moved.call(two, take), moved.call(three, take));
    // all on one thread
    let gave = std::thread::spawn(move || block_on(async { tokio::join!(calls.0, calls.1, calls.2) }))
        .join()
        .unwrap();
    assert_eq!((gave.0.unwrap(), gave.1.unwrap(), gave.2.unwrap()), (1, 1, 1));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_coroutine_left_waiting_goes_on_after_the_function_has_returned() {
    let script = script();
    let moved = script.moved(
        "return function()
            local co = coroutine.create(function() tell(wait(2)); nap(1); tell('napped') end)
            coroutine.resume(co)
            return coroutine.status(co)
        end",
    );
    assert_eq!(on_a_thread(&moved).unwrap(), "suspended");
    assert!(script.told.try_recv().is_err());
    script.offer.gates[2].come();
    assert_eq!((script.told(), script.told()), ("open".to_owned(), "napped".to_owned()));
}

/// The scheduler of a VM steps on the thread of whoever is in it, if someone is, and never holds one of its own.
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_coroutine_goes_on_in_a_vm_that_is_in_use() {
    let script = script();
    let moved = script.moved(
        "return function()
            local done = false
            coroutine.wrap(function() for _ = 1, 20 do nap(1) end; done = true; tell('done') end)()
            while not done do nap(1) end
            return 'seen'
        end",
    );
    assert_eq!(on_a_thread(&moved).unwrap(), "seen");
    assert_eq!(script.told(), "done");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn neocs_own_functions_wait_in_a_function_a_library_calls() {
    let script = script();
    let moved = script.moved("return function() return nap(5) + nap(6) end");
    assert_eq!(on_a_thread(&moved).unwrap(), "11");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn where_it_cannot_wait_it_says_so() {
    let script = script();
    let moved = script.moved("return function() return wait(3) end");
    let why = moved.visit(|_, f| f.call::<()>(())).unwrap_err().to_string();
    assert!(why.contains("attempt to yield across"), "{why}");
    let moved = script.moved("return function() coroutine.yield(1) end");
    let why = on_a_thread(&moved).unwrap_err().to_string();
    assert!(why.contains("yielded: there is nothing here to resume it"), "{why}");
}

/// As when the client of a server is gone: the script is told where it waits, once, and can close what it has open.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_that_is_given_up_is_told_and_then_stops() {
    for waits in ["wait(2)", "nap(60000)"] {
        let script = script();
        let moved = script.moved(&format!(
            "return function()
                tell('waits')
                local ok, why = pcall(function() {waits} end)
                tell(`{{ok}} {{why}}`)
                while true do pcall(function() {waits} end); tell('goes on') end
            end"
        ));
        let mut call = Box::pin(moved.call(|_| Ok(MultiValue::new()), |_, _| Ok(())));
        assert!(call.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending());
        assert_eq!(script.told(), "waits");
        drop(call);
        let why = script.told();
        assert!(why.starts_with("false") && why.contains(neoc_abi::GIVEN_UP), "{why}");
        // the VM is free for others, and that coroutine is over
        assert_eq!(on_a_thread(&script.moved("return function() return 'free' end")).unwrap(), "free");
        assert!(script.told.recv_timeout(Duration::from_millis(50)).is_err());
    }
}

/// A script cannot take a coroutine away from what it waits for, and is never given something else for the answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_script_cannot_resume_what_waits() {
    for waits in ["wait(2)", "nap(60000)"] {
        let script = script();
        let moved = script.moved(&format!(
            "return function()
                local waits = coroutine.running()
                coroutine.wrap(function() nap(1); tell(tostring(select(2, coroutine.resume(waits)))) end)()
                return {waits}
            end"
        ));
        let mut call = Box::pin(moved.call(|_| Ok(MultiValue::new()), |_, _| Ok(())));
        assert!(call.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending());
        let why = script.told();
        assert!(why.contains(neoc_abi::NOT_YOURS), "{why}");
        drop(call);
    }
}

/// What is raised is the module's own, and the coroutine that gave up can go on.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_error_is_raised_where_the_script_waits() {
    let script = script();
    let source =
        "local function twice() local await, coming = at(1); await(coming); return pcall(await, coming) end
        return function() local ok, why = twice(); return `{ok} {why}` end";
    let moved = script.moved(source);
    let why = on_a_thread(&moved).unwrap();
    assert!(why.starts_with("false") && why.contains("already waited for"), "{why}");
    let main = script.load(
        &source
            .replace("return function() local ok", "do local ok")
            .replace("return `", "tell(`")
            .replace("{why}` end", "{why}`) end"),
    );
    Scheduler::run(&script.lua, main).await.unwrap();
    let why = script.told();
    assert!(why.starts_with("false") && why.contains("already waited for"), "{why}");
}

/// What it gives in two VMs: the second is entered while the first is still in use.
fn in_two_vms(moved: &Moved, first: &str, second: &str) -> (String, String) {
    let visit = |arg: String, inside: &dyn Fn()| {
        moved
            .visit(|_, f| {
                let gave = f.call::<Value>(arg)?.to_string()?;
                inside();
                Ok(gave)
            })
            .unwrap_or_else(|error| error.to_string())
    };
    let other = Mutex::new(String::new());
    let one = visit(first.to_owned(), &|| {
        std::thread::scope(|scope| {
            scope.spawn(|| *other.lock().unwrap() = visit(second.to_owned(), &|| ()));
        });
    });
    (one, other.into_inner().unwrap())
}

const CACHE: &str = "
    local store, hits, seen = shelf(), 0, {}
    local M = { store = store, names = { 'a' }, inner = { deep = shelf() } }
    function M.put(name, n) store:put(name, n) end
    function M.get(name) return store:get(name) end
    function M.hit() hits += 1; return hits end
    function M.hits() return hits end
    function M.see(name) seen[name] = true; local n = 0; for _ in seen do n += 1 end; return n end
    return M";

#[tokio::test]
async fn a_shared_object_in_a_module_is_one_for_all_vms() {
    let script = script_with(&[
        ("cache.luau", CACHE),
        ("users.luau", "local cache = require('./cache'); return { cached = cache.get, cache = cache }"),
    ]);
    let moved = script.moved(
        "local cache, users = require('./cache'), require('./users')
        cache.put('main', 1)
        return function(what)
            if what == 'fill' then cache.put('vm', 2); cache.inner.deep:put('deep', 3); return 'filled' end
            return `{cache.get('main')} {cache.store:get('vm')} {users.cached('vm')} {cache.inner.deep:get('deep')} {users.cache == cache}`
        end",
    );
    assert_eq!(in_two_vms(&moved, "fill", "read"), ("filled".to_owned(), "1 2 2 3 true".to_owned()));
    assert_eq!(script.offer.shelves.load(Ordering::SeqCst), 2);
}

/// Functions that share a variable still do, and it is the VM's own.
#[tokio::test]
async fn what_a_module_keeps_in_lua_is_each_vms_own() {
    let script = script_with(&[("cache.luau", CACHE)]);
    let moved = script.moved(
        "local cache = require('./cache')
        cache.hit(); cache.see('main')
        return function(what) cache.hit(); table.insert(cache.names, what); return `{cache.hit()} {cache.hits()} {cache.see(what)} {#cache.names}` end",
    );
    assert_eq!(in_two_vms(&moved, "x", "y"), ("3 3 2 2".to_owned(), "3 3 2 2".to_owned()));
}

#[tokio::test]
async fn a_module_with_something_for_one_thread_says_so_where_it_is_used() {
    let script = script_with(&[(
        "m.luau",
        "local mine, co = note(), coroutine.create(print)
        return { ok = function() return 'ok' end, mine = function() return mine.x end, co = function() return co.x end }",
    )]);
    let moved = script.moved("local m = require('./m'); return function(what) return m[what]() end");
    let (one, two) = in_two_vms(&moved, "ok", "mine");
    assert_eq!(one, "ok");
    assert!(two.contains("`mine`: it is an object that only one thread may use"), "{two}");
    let (_, two) = in_two_vms(&moved, "ok", "co");
    assert!(two.contains("`co`: a coroutine belongs to"), "{two}");
}

/// The rule for what the function itself captured is the stricter one, wherever its code is.
#[tokio::test]
async fn what_the_function_itself_captured_is_still_refused_by_name() {
    let script = script_with(&[("cache.luau", CACHE)]);
    let made: Function = script.load("local seen = {}; return function() return seen end").call(()).unwrap();
    let why = Moved::new(&script.lua, &made).err().unwrap().to_string();
    assert!(why.contains("`seen`: it is a table that can be changed"), "{why}");
}
