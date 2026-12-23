//! Functions moved and called from other threads, with the C interface a module uses.

use std::ffi::{c_int, c_void};
use std::sync::Arc;

use mlua::{Function, LightUserData, Lua, Value, ffi};

use crate::{Host, keep_module, keep_source, publish};

/// VMs with a `require` that knows one module, `@m`, a table with one function.
struct Plain;

fn engine() -> mlua::Result<Lua> {
    let lua = Lua::new();
    lua.set_compiler(mlua::chunk::Compiler::new().set_debug_level(2));
    let l = lua.clone();
    let require = lua.create_function(move |lua, name: String| {
        if let Some(known) = lua.named_registry_value::<Option<Value>>("test.m")? {
            return Ok(known);
        }
        let module = lua.create_table()?;
        module.raw_set("double", lua.create_function(|_, n: i64| Ok(n * 2))?)?;
        let module = Value::Table(module);
        lua.set_named_registry_value("test.m", &module)?;
        keep_module(lua, &module, &name, "@main", false)?;
        Ok(module)
    })?;
    l.globals().raw_set("require", require)?;
    Ok(lua)
}

impl Host for Plain {
    fn engine(&self) -> mlua::Result<Lua> {
        engine()
    }
    fn load(&self, lua: &Lua, source: &[u8], name: &str) -> mlua::Result<Function> {
        let own = lua.create_table()?;
        let reads = lua.create_table()?;
        reads.raw_set("__index", lua.globals())?;
        own.set_metatable(Some(reads))?;
        lua.load(source).set_name(name).set_environment(own).into_function()
    }
}

/// One owner of a moved function.
struct Moved(neoc_abi::Moved);
unsafe impl Send for Moved {}
impl Clone for Moved {
    fn clone(&self) -> Self {
        Self(neoc_abi::Moved { data: unsafe { (self.0.clone)(self.0.data) }, ..self.0 })
    }
}
impl Drop for Moved {
    fn drop(&mut self) {
        unsafe { (self.0.drop)(self.0.data) }
    }
}

struct Asked {
    number: i64,
    answer: Result<String, String>,
    vm: usize,
}

unsafe extern "C" fn body(arg: *mut c_void, state: *mut c_void, function: c_int, vm: usize) {
    let asked = unsafe { &mut *arg.cast::<Asked>() };
    let lua = unsafe { Lua::get_or_init_from_ptr(state.cast()) };
    let f: Function = unsafe {
        lua.exec_raw((), |state| _ = ffi::lua_rawgeti(state, ffi::LUA_REGISTRYINDEX, function.into()))
    }
    .unwrap();
    asked.answer = f.call::<Value>(asked.number).and_then(|v| v.to_string()).map_err(|e| e.to_string());
    asked.vm = vm;
}
unsafe extern "C" fn told(arg: *mut c_void, text: *const u8, len: usize) {
    let text = unsafe { std::slice::from_raw_parts(text, len) };
    unsafe { &mut *arg.cast::<Asked>() }.answer = Err(String::from_utf8_lossy(text).into_owned());
}

impl Moved {
    fn call(&self, number: i64) -> (Result<String, String>, usize) {
        let mut asked = Asked { number, answer: Err(String::new()), vm: neoc_abi::ANY };
        let _how = unsafe { (self.0.enter)(self.0.data, neoc_abi::ANY, body, told, (&raw mut asked).cast()) };
        (asked.answer, asked.vm)
    }
}

/// Runs `script`, which returns a function, and moves that.
fn moved(script: &str) -> Result<Moved, String> {
    let lua = engine().unwrap();
    publish(&lua, Arc::new(Plain)).unwrap();
    keep_source(&lua, "@main", script.as_bytes()).unwrap();
    let f: Function = Plain.load(&lua, script.as_bytes(), "@main").unwrap().call(()).unwrap();
    let make: Function = lua.named_registry_value(neoc_abi::MOVED).unwrap();
    let (at, _out) = make.call::<(LightUserData, Value)>(f).map_err(|e| e.to_string())?;
    Ok(Moved(unsafe { *at.0.cast::<neoc_abi::Moved>() }))
}

fn answers(script: &str, number: i64) -> String {
    moved(script).unwrap().call(number).0.unwrap()
}

#[test]
fn a_function_takes_what_it_captured_along() {
    let script = "
        local m, insert, name = require('@m'), table.insert, 'n'
        local double = m.double
        local routes = table.freeze({ a = table.freeze({ 7 }), again = double })
        local function down(n) return if n == 0 then 0 else 1 + down(n - 1) end
        function helper(n) return n + 1 end
        return function(n)
            local t = {}; insert(t, name)
            return `{t[1]} {double(n)} {m.double(n)} {routes.a[1]} {routes.again(n)} {down(n)} {helper(n)} {table.isfrozen(routes)}`
        end";
    assert_eq!(answers(script, 5), "n 10 10 7 10 5 6 true");
}

#[test]
fn what_cannot_be_in_two_threads_is_refused_by_name() {
    for (script, named) in [
        ("local n = 0; return function() n += 1; return n end", "`n`: it is assigned more than once"),
        ("local seen = {}; return function() return seen end", "`seen`: it is a table that can be changed"),
        ("local t = table.freeze({ x = {} }); return function() return t end", "`t`.x: it is a table"),
        ("local b = buffer.create(1); return function() return b end", "`b`: a buffer"),
        ("local c = coroutine.create(print); return function() return c end", "`c`: a coroutine"),
        ("local w = coroutine.wrap(print); return function() return w end", "`w`: it is a Rust function"),
    ] {
        let why = moved(script).err().unwrap_or_default();
        assert!(why.contains(named), "{script}: {why}");
    }
}

#[test]
fn values_in_each_other_go_along_down_to_a_depth_and_no_further() {
    let tables = |deep: i64| {
        format!(
            "local function make(n) return table.freeze({{ below = if n == 0 then nil else make(n - 1) }}) end
            local t = make({deep})
            return function() local n, at = 0, t; while at.below do n, at = n + 1, at.below end; return n end"
        )
    };
    let functions = |deep: i64| {
        format!(
            "local function make(n) local below = if n == 0 then nil else make(n - 1)
                return function() return if below then below() + 1 else 0 end end
            return make({deep})"
        )
    };
    for script in [&tables as &dyn Fn(i64) -> String, &functions] {
        assert_eq!(answers(&script(95), 0), "95");
        let why = moved(&script(5000)).err().unwrap_or_default();
        assert!(why.contains("it is too deep in other values"), "{}", &why[..why.len().min(300)]);
    }
}

#[test]
fn a_global_that_could_not_come_says_why_when_it_is_read() {
    let f = moved("seen = {}; return function(n) if n == 0 then return missing == nil end return seen end")
        .unwrap();
    assert_eq!(f.call(0).0.unwrap(), "true");
    assert!(f.call(1).0.unwrap_err().contains("the global `seen`: it is a table that can be changed"));
}

/// Calls from several threads run at the same time, each thread's in its own VM, and an error is the call's own.
#[test]
fn threads_run_it_at_the_same_time() {
    let f = moved("return function(n) if n < 0 then error('no') end local s = 0 for i = 1, n do s += i % 3 end return s end").unwrap();
    let cores = std::thread::available_parallelism().unwrap().get();
    let used: std::collections::HashSet<usize> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let f = f.clone();
                scope.spawn(move || {
                    assert!(f.call(-1).0.unwrap_err().contains("no"));
                    (0..200)
                        .map(|_| f.call(3000))
                        .inspect(|(r, _)| assert_eq!(r.as_deref(), Ok("3000")))
                        .fold(None, |_, x| Some(x))
                        .unwrap()
                        .1
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert!(used.len() > 1 || cores == 1, "{used:?}");
}

/// A function that is gone is let go of in every VM that had it.
#[test]
fn a_function_that_is_gone_is_let_go_of() {
    let lua = engine().unwrap();
    publish(&lua, Arc::new(Plain)).unwrap();
    keep_source(&lua, "@main", b"local big = string.rep('x', 1000000) return function() return #big end")
        .unwrap();
    let f: Function = lua
        .load("local big = string.rep('x', 1000000) return function() return #big end")
        .set_name("@main")
        .call(())
        .unwrap();
    let make: Function = lua.named_registry_value(neoc_abi::MOVED).unwrap();
    let workers = crate::Mine::of(&lua).unwrap().0.unwrap();
    let mut used = Vec::new();
    for _ in 0..30 {
        let (at, _out) = make.call::<(LightUserData, Value)>(&f).unwrap();
        let moved = Moved(unsafe { *at.0.cast::<neoc_abi::Moved>() });
        assert_eq!(moved.call(0).0.unwrap(), "1000000");
        let vm = workers.vms.iter().find_map(std::sync::OnceLock::get).unwrap();
        let vm = vm.engine.lock();
        vm.lua.gc_collect().unwrap();
        used.push(vm.lua.used_memory());
    }
    assert!(used[29] < used[1] + 1_000_000, "{used:?}");
}

/// Something that could not go is refused wherever it is met, not only the first time.
#[test]
fn what_was_refused_once_stays_refused() {
    let why = moved("local t = {}; g = t; h = function() return t end; return function() return h() end")
        .unwrap()
        .call(0)
        .0;
    assert!(why.as_ref().unwrap_err().contains("it is a table that can be changed"), "{why:?}");
}

#[test]
fn a_global_cannot_be_assigned_in_another_vm() {
    let why = moved("seen = 1; return function() seen = 2 end").unwrap().call(0).0.unwrap_err();
    assert!(why.contains("readonly"), "{why}");
}

/// The VMs go when nothing can call into them any more, whichever goes last: the script or the function.
#[test]
fn the_vms_end_with_the_script() {
    let lua = engine().unwrap();
    publish(&lua, Arc::new(Plain)).unwrap();
    let script = "return function() return 1 end";
    keep_source(&lua, "@main", script.as_bytes()).unwrap();
    let f: Function = Plain.load(&lua, script.as_bytes(), "@main").unwrap().call(()).unwrap();
    let make: Function = lua.named_registry_value(neoc_abi::MOVED).unwrap();
    let moved =
        Moved(unsafe { *make.call::<(LightUserData, Value)>(&f).unwrap().0.0.cast::<neoc_abi::Moved>() });
    let workers = crate::Mine::of(&lua).unwrap().1;
    drop((make, f, lua));
    assert_eq!(moved.call(0).0.unwrap(), "1");
    drop(moved);
    assert!(workers.upgrade().is_none());
}

/// More functions than processors that wait for each other outside Luau: each gets a VM in the end.
#[test]
fn functions_that_wait_for_each_other_all_run() {
    static HERE: std::sync::Barrier = std::sync::Barrier::new(12);
    unsafe extern "C" fn meets(arg: *mut c_void, _: *mut c_void, _: c_int, _: usize) {
        HERE.wait();
        unsafe { &mut *arg.cast::<Asked>() }.answer = Ok("met".to_owned());
    }
    let f = moved("return function() end").unwrap();
    std::thread::scope(|scope| {
        for _ in 0..12 {
            let f = f.clone();
            scope.spawn(move || {
                let f = f;
                let mut asked = Asked { number: 0, answer: Err(String::new()), vm: 0 };
                let how =
                    unsafe { (f.0.enter)(f.0.data, neoc_abi::ANY, meets, told, (&raw mut asked).cast()) };
                assert_eq!((how, asked.answer.as_deref()), (neoc_abi::ENTERED, Ok("met")));
            });
        }
    });
}

/// What is asked of a VM that is taken is done by whoever is in it, before they leave.
#[test]
fn a_taken_vm_does_what_was_asked_once_it_is_left() {
    unsafe extern "C" fn count(arg: *mut c_void, _: *mut c_void, function: c_int, _: usize) {
        assert_eq!(function, 0);
        unsafe { &*arg.cast::<std::sync::atomic::AtomicUsize>() }
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
    let done = std::sync::atomic::AtomicUsize::new(0);
    let at = (&raw const done).cast_mut().cast::<c_void>();
    let f = moved("return function(n) return n end").unwrap();
    let vm = f.call(1).1;
    unsafe { (f.0.later)(f.0.data, vm, count, at) };
    assert_eq!(done.load(std::sync::atomic::Ordering::SeqCst), 1);
    let workers = unsafe { &*f.0.data.cast::<crate::Program>() }.workers.upgrade().unwrap();
    let inside = workers.vm(vm).unwrap().engine.lock();
    std::thread::scope(|scope| {
        let f = f.clone();
        let at = at as usize;
        scope.spawn(move || {
            let f = f;
            unsafe { (f.0.later)(f.0.data, vm, count, at as *mut c_void) };
        });
    });
    assert_eq!(done.load(std::sync::atomic::Ordering::SeqCst), 1);
    drop(inside);
    workers.vm(vm).unwrap().catch_up(vm);
    assert_eq!(done.load(std::sync::atomic::Ordering::SeqCst), 2);
}
