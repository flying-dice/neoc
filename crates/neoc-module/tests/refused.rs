//! What Luau refuses is an error that a script can catch, never the end of the process.
//!
//! Luau raises its errors as C++ exceptions, and Rust ends the process when one of those comes to a `catch_unwind`, which every
//! function of a module runs in. So a call that is made without a net (`Lua::allocates_freely`) must be one that cannot be
//! refused: the rule is in `vendor/mlua-ir/crates/mlua-ir/src/place.rs`. A test that fails here ends the whole run.

// clippy's allow-*-in-tests covers #[test] functions only
#![allow(unsafe_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::ffi::c_int;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::task::{Context, Poll};

use mlua::{Function, Lua, Table, UserData, Value, ffi};
use neoc_module::mlua;
use neoc_module::mlua_ir::{Buffer, Bytes, IntoReturn, Out};
use neoc_module::wait::{Awaited, awaits};

/// The longest that Luau makes a string or a buffer.
const LONGEST: usize = 1 << 30;

trait Gives {
    type R: IntoReturn;
    fn gives() -> Self::R;
}

/// A function as a generated module has it: one of Luau's own C functions, whose body runs in a `catch_unwind` and puts its
/// result where Luau has it.
unsafe extern "C-unwind" fn call<G: Gives>(state: *mut ffi::lua_State) -> c_int {
    // SAFETY: Luau called this in `state`, with room for a few values; nothing is left to drop when it raises.
    unsafe {
        let lua = Lua::get_or_init_from_ptr(state);
        let done = catch_unwind(AssertUnwindSafe(|| {
            lua.on_state(state, || G::gives().put_all(&Out::new(lua, "call", state, lua.allocates_freely())))
        }));
        match done {
            Ok(Ok(count)) => count,
            Ok(Err(error)) => Lua::raise(state, error),
            Err(_) => Lua::raise(state, mlua::Error::runtime("it panicked")),
        }
    }
}

macro_rules! gives {
    ($($name:ident: $r:ty = $e:expr;)*) => { $(
        struct $name;
        impl Gives for $name {
            type R = $r;
            fn gives() -> $r { $e }
        }
    )* };
}

fn add<G: Gives>(lua: &Lua, name: &str) {
    // SAFETY: `call` is made to be called by Luau.
    let f = unsafe { lua.create_c_function(call::<G>).unwrap() };
    lua.globals().set(name, f).unwrap();
}

/// A state without a limit for its memory, and one with a limit that is never met.
fn both(test: impl Fn(&Lua)) {
    for limit in [0, 8 << 30] {
        let lua = neoc_module::testing::lua();
        lua.set_memory_limit(limit).unwrap();
        test(&lua);
    }
}

fn zeros() -> Vec<u8> {
    vec![0; LONGEST + 1]
}

gives! {
    Text: String = String::from_utf8(zeros()).unwrap();
    Some_: Option<String> = Some(Text::gives());
    Raw: Bytes = Bytes(zeros());
    Pair: (f64, Bytes) = (1.0, Bytes(zeros()));
    Room: Buffer = Buffer(zeros());
    List: Vec<Bytes> = vec![Bytes(zeros())];
    Map: BTreeMap<String, Bytes> = BTreeMap::from([("a".to_owned(), Bytes(zeros()))]);
}

#[test]
fn a_text_too_long_for_luau_is_an_error() {
    both(|lua| {
        add::<Text>(lua, "text");
        add::<Some_>(lua, "some");
        add::<Raw>(lua, "raw");
        add::<Pair>(lua, "pair");
        add::<Room>(lua, "room");
        add::<List>(lua, "list");
        add::<Map>(lua, "map");
        for name in ["text", "some", "raw", "pair", "room", "list", "map"] {
            let said: String = lua
                .load(format!("local ok, e = pcall({name}); assert(not ok); return tostring(e)"))
                .eval()
                .unwrap();
            println!("{name}: {}", said.lines().next().unwrap());
        }
        // and what the script has is as it was
        lua.load("assert(#string.rep('a', 1000) == 1000)").exec().unwrap();
    });
}

gives! {
    Ten: Vec<String> = (0..10).map(|n| format!("item number {n} of the list")).collect();
    Ages: BTreeMap<String, f64> = (0..10).map(|n| (format!("key number {n} of the map"), f64::from(n))).collect();
    Line: String = "a line of text that is not short".repeat(4);
    Block: Buffer = Buffer(vec![7; 300]);
    Three: (String, Bytes, Option<String>) = (Line::gives(), Bytes(vec![1; 100]), Some("and this".to_owned()));
}

/// Something to wait for that is there at once.
struct Ready;
impl UserData for Ready {}
impl Awaited for Ready {
    fn begin(&self) -> mlua::Result<()> {
        Ok(())
    }
    fn poll(&self, _: &Lua, _: &mut Context<'_>, out: &Out<'_>) -> Poll<mlua::Result<c_int>> {
        Poll::Ready(Three::gives().put_all(out))
    }
    fn end(&self, _: &Lua) -> mlua::Result<()> {
        Ok(())
    }
}

fn everything(lua: &Lua) -> Function {
    add::<Ten>(lua, "ten");
    add::<Ages>(lua, "ages");
    add::<Line>(lua, "line");
    add::<Block>(lua, "block");
    add::<Three>(lua, "three");
    lua.globals().set("ready", lua.create_userdata(Ready).unwrap()).unwrap();
    lua.globals().set("await", awaits::<Ready>(lua).unwrap()).unwrap();
    lua.load(
        "local all = {}
         for _, f in { ten, ages, line, block, three, function() return await(ready) end } do
             local got = { pcall(f) }
             -- one that has no memory is told, and the next is tried
             table.insert(all, got[1])
             table.insert(all, got[2])
         end
         return #all",
    )
    .into_function()
    .unwrap()
}

/// Memory ends at every place it can: the limit is moved up a little at a time.
#[test]
fn no_memory_is_an_error_wherever_it_ends() {
    let (mut failed, mut passed) = (0, 0);
    for step in 0..1500 {
        let lua = neoc_module::testing::lua();
        let run = everything(&lua);
        lua.gc_collect().unwrap();
        lua.set_memory_limit(lua.used_memory() + step * 16).unwrap();
        match run.call::<Value>(()) {
            Ok(_) => passed += 1,
            Err(_) => failed += 1,
        }
        lua.set_memory_limit(0).unwrap();
        assert_eq!(run.call::<i32>(()).unwrap(), 12, "the state is as good as before");
    }
    println!("{failed} calls ended for want of memory, {passed} went on");
    assert!(failed > 10 && passed > 10);
}

/// Every depth of the stack at which a call is just possible, and just not.
#[test]
fn a_full_stack_is_an_error() {
    both(|lua| {
        everything(lua);
        let (good, bad): (i32, i32) = lua
            .load(
                "local good, bad = 0, 0
                 local function sweep()
                     for count = 0, 200 do
                         local more = table.create(count, 1)
                         for _, f in { ten, ages, line, block, three } do
                             if pcall(f, unpack(more)) then good += 1 else bad += 1 end
                         end
                         if pcall(await, ready, unpack(more)) then good += 1 else bad += 1 end
                     end
                 end
                 local function deep(left, work, ...)
                     if left == 0 then return work() end
                     local a = deep(left - 1, work, ...)
                     return a
                 end
                 local function down(count)
                     local args = table.create(count, 1)
                     local fits, not_ = 0, 100000
                     while not_ - fits > 1 do
                         local n = (fits + not_) // 2
                         if pcall(deep, n, function() end, unpack(args)) then fits = n else not_ = n end
                     end
                     for left = fits - 2, fits do pcall(deep, left, sweep, unpack(args)) end
                     return fits
                 end
                 for _, count in { 1, 100, 199, 200 } do
                     print(count, down(count), coroutine.wrap(down)(count))
                 end
                 return good, bad",
            )
            .eval()
            .unwrap();
        println!("{good} calls had room, {bad} did not");
        assert!(good > 100 && bad > 100);
    });
}

/// A table of as many entries as Luau allows, and one more by each kind of write. It is run by name: `cargo test -p neoc-module --test refused -- --ignored`.
#[test]
#[ignore = "takes 3 GB"]
fn a_table_too_large_for_luau_is_an_error() {
    const MOST: usize = 1 << 26;
    let lua = Lua::new();
    let full = lua.create_table_with_capacity(MOST, MOST).unwrap();
    // its list is full, and its keys
    lua.load("local t, most = ...; for n = 1, most do t[n] = true; t[-n] = true end")
        .call::<()>((&full, MOST))
        .unwrap();
    let refused = |what: &str, done: Result<mlua::Result<()>, Box<dyn std::any::Any + Send>>| {
        let error = done.expect("no panic").expect_err(what).to_string();
        println!("{what}: {error}");
        assert!(error.contains("table overflow"), "{what}: {error}");
    };
    let try_ = |f: &dyn Fn(&Table) -> mlua::Result<()>| catch_unwind(AssertUnwindSafe(|| f(&full)));
    refused("raw_set", try_(&|t| t.raw_set("one more", true)));
    refused("set", try_(&|t| t.set("one more", true)));
    refused("raw_push", try_(&|t| t.raw_push(true)));
    refused("push", try_(&|t| t.push(true)));
    let key = "one more".to_owned();
    refused("a value of a map", try_(&move |t| t.raw_set(key.as_str(), 1.0)));
    drop(full);
    lua.gc_collect().unwrap();
    // and one that is made from what there is
    let made = catch_unwind(AssertUnwindSafe(|| {
        lua.create_table_from((0..=1 << 26).map(|n| (-0.5 - f64::from(n), true))).map(drop)
    }));
    let error = made.expect("no panic").expect_err("too many").to_string();
    println!("create_table_from: {error}");
    assert!(error.contains("table overflow"), "{error}");
}
