//! Luau's native code and collector as every engine of neoc has them.
#![allow(unsafe_code)]

use mlua::Lua;

/// How much the heap may grow, in percent of what was alive, before the next collection has ended. Luau's own is 200.
/// With 60,000 records alive and requests that make garbage, 150 has a third less memory for the same rate.
const HEAP_GOAL: std::os::raw::c_int = 150;

/// What makes scripts fast and their heap small, the same for every engine:
/// - native code for each function that is called often or has a loop, compiled once for all engines of the process
///   (`vendor/luau0-src/NEOC.md`). It needs built-ins that are settled when a chunk loads ([`make_read_only`](crate::engine::make_read_only)) to be of
///   use for them. Where the system gives no executable memory everything is interpreted, and `NEOC_NATIVE=off` has that
///   too, for finding out whether native code is what is wrong;
/// - [`HEAP_GOAL`].
///
/// It goes before anything is loaded: what was loaded before stays interpreted.
pub(crate) fn tune(lua: &Lua) -> mlua::Result<()> {
    lua.gc_set_mode(mlua::state::GcMode::Incremental(mlua::state::GcIncParams::default().goal(HEAP_GOAL)));
    // SAFETY: the two calls take a live state, which mlua gives, and neither raises nor leaves anything on its stack.
    unsafe {
        lua.exec_raw::<()>((), |state| {
            if mlua_sys::luau_codegen_supported() != 0 {
                mlua_sys::luau_codegen_create(state);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::c_int;

    use mlua::Function;

    use super::*;
    use crate::engine::make_engine;

    unsafe extern "C-unwind" {
        // vendor/luau0-src: whether the function at the index has native code
        fn luau_codegen_isnative(state: *mut mlua_sys::lua_State, index: c_int) -> c_int;
    }

    fn is_native(lua: &Lua, function: &Function) -> bool {
        // SAFETY: the one value on the stack is a function, and nothing is raised.
        unsafe {
            lua.exec_raw(function, |state| {
                let native = luau_codegen_isnative(state, 1);
                mlua_sys::lua_settop(state, 0);
                mlua_sys::lua_pushboolean(state, native);
            })
        }
        .expect("a boolean")
    }

    /// Whether there is native code here at all: not under `NEOC_NATIVE=off`, nor on a processor Luau has none for.
    fn native_here() -> bool {
        // SAFETY: it takes nothing and reads what the processor is.
        std::env::var_os("NEOC_NATIVE").is_none() && unsafe { mlua_sys::luau_codegen_supported() } != 0
    }

    #[test]
    fn a_function_called_often_or_with_a_loop_gets_native_code() {
        if !native_here() {
            return;
        }
        let lua = make_engine().expect("engine");
        let (plain, looping, eager): (Function, Function, Function) = lua
            .load(
                "return function(a) return a + 1 end,
                    function(n) local s = 0 for i = 1, n do s += i end return s end,
                    @native function(a) return a * 2 end",
            )
            .eval()
            .expect("functions");
        for (function, calls) in [(&plain, 200), (&looping, 1), (&eager, 1)] {
            for call in 1..=calls {
                assert!(!is_native(&lua, function), "before call {call} of {calls}");
                let _: f64 = function.call(3).expect("a number");
            }
            assert!(is_native(&lua, function), "after {calls} calls");
        }
        // an engine that loads the same has the native code from the first call
        let other = make_engine().expect("engine");
        let again: Function = other
            .load(
                "return function(a) return a + 1 end,
                    function(n) local s = 0 for i = 1, n do s += i end return s end,
                    @native function(a) return a * 2 end",
            )
            .eval()
            .expect("a function");
        let _: f64 = again.call(3).expect("a number");
        assert!(is_native(&other, &again));
    }

    /// What a script can see of how it runs: results, error messages with their lines, tracebacks, and yields through
    /// everything that may yield.
    const VISIBLE: &str = r##"
        local said = {}
        local function say(...) table.insert(said, table.concat({ ... }, " ")) end

        local function inner(kind, x)
            if kind == 1 then return x.missing.field end
            if kind == 2 then return x + {} end
            if kind == 3 then error("raised " .. x) end
            if kind == 4 then error({ code = x }) end
            if kind == 5 then return #x end
            if kind == 6 then return debug.traceback("trace") end
            return debug.info(1, "l"), debug.info(2, "n")
        end
        local function outer(kind, x)
            local a, b = inner(kind, x)
            return a, b
        end
        local function deep(n) return if n == 0 then 0 else 1 + deep(n - 1) end
        local function forever(n) return 1 + forever(n + 1) end
        local function varying(...) local a, b = ... return select("#", ...), a, b end
        local Lazy = setmetatable({}, {
            __index = function(_, key) return key .. "!" end,
            __call = function(_, a) return a * 2 end,
            __add = function(_, b) return b + 100 end,
            __lt = function() return true end,
        })
        local function gives(n)
            local got = pcall(function() coroutine.yield(n) end)
            local ok, err = pcall(function() coroutine.yield(n + 1) error("after a yield") end)
            for _, value in { 1, 2 } do coroutine.yield(value) end
            return tostring(got), tostring(ok), err
        end
        local function counter()
            local count = 0
            return function() count += 1 return count end
        end

        for round = 1, 250 do
            local log = if round == 1 or round == 199 or round == 200 or round == 201 or round == 250
                then say else function() end
            for kind = 1, 7 do
                local ok, a, b = pcall(outer, kind, if kind == 5 then 5 else 7)
                log(kind, tostring(ok), if type(a) == "table" then "code " .. a.code else tostring(a), tostring(b))
            end
            log(deep(150), table.concat({ varying() }), select("#", varying(nil, 2, 3)), (varying(nil, 2)))
            log(Lazy.name, Lazy(4), Lazy + 1, tostring(Lazy < Lazy))
            local thread, steps = coroutine.create(gives), {}
            repeat
                local results = { coroutine.resume(thread, round) }
                for i, value in results do results[i] = tostring(value) end
                table.insert(steps, table.concat(results, ","))
            until coroutine.status(thread) == "dead"
            log(table.concat(steps, ";"))
            local next = counter()
            next()
            log(next(), 7 // 2, -7 % 3, 2 ^ 0.5, 1 / 0, 0 / 0 ~= 0 / 0 and "nan" or "?")
            local list = { 5, 3, 9, 1 }
            table.sort(list, function(a, b) return a > b end)
            log(table.concat(list, ","), select(2, pcall(table.sort, { 3, 1, 2 }, function() error("in sort") end)))
            local text = string.gsub("a-b-c", "%a", function(letter) return string.upper(letter) .. round end)
            log(text, buffer.readi32(buffer.create(8), 4), select(2, pcall(buffer.readi32, buffer.create(8), 6)))
        end
        for _ = 1, 3 do
            local ok, err = pcall(forever, 1)
            say(tostring(ok), string.sub(tostring(err), 1, 60))
        end
        return table.concat(said, "\n")
    "##;

    #[test]
    fn native_code_does_what_the_interpreter_does() {
        let run = |lua: &Lua| -> String { lua.load(VISIBLE).set_name("@visible").eval().expect("script") };
        let interpreter = Lua::new();
        interpreter.set_compiler(mlua::chunk::Compiler::new().set_optimization_level(2).set_debug_level(2));
        let (expected, got) = (run(&interpreter), run(&make_engine().expect("engine")));
        for (expected, got) in expected.lines().zip(got.lines()) {
            assert_eq!(got, expected);
        }
        assert_eq!(got.len(), expected.len());
        assert!(got.contains("visible:6: attempt to index number with 'missing'"), "{got}");
    }

    /// vendor/luau0-src writes the numbers of a concatenation straight into the result.
    #[test]
    fn numbers_in_a_concatenation_read_as_they_do_by_themselves() {
        let lua = make_engine().expect("engine");
        let said: Vec<String> = lua
            .load(
                r#"
                local one, half, none, large = 1, -0.5, 0 / 0, 2 ^ 80
                local own = setmetatable({}, { __concat = function(a, b)
                    return if type(a) == "table" then "[" .. b .. "]" else a .. "[]"
                end })
                local long = string.rep("x", 600)
                return {
                    one .. half, one .. "", "" .. one, "a" .. one .. "b" .. half .. "c" .. large .. tostring(none ~= none),
                    one .. 2 .. 3 .. 4 .. 5 .. 6 .. 7 .. "." .. 8,
                    own .. one .. half, one .. half .. own, one .. half .. own .. one .. half,
                    tostring(long .. one .. long .. half == long .. "1" .. long .. "-0.5"),
                    select(2, pcall(function() return one .. half .. nil end)),
                    (select(2, pcall(function() return {} .. one end))),
                }
                "#,
            )
            .set_name("@cat")
            .eval()
            .expect("script");
        assert_eq!(
            said,
            [
                "1-0.5",
                "1",
                "1",
                "a1b-0.5c1.2089258196146292e+24true",
                "1234567.8",
                "[1-0.5]",
                "1-0.5[]",
                "1-0.5[1-0.5]",
                "true",
                "cat:12: attempt to concatenate number with nil",
                "cat:13: attempt to concatenate table with number",
            ]
        );
    }

    /// Engines come and go on several threads, load the same source and different ones, and share native code: each
    /// has what its own source says, and pages that were given back are used again.
    #[test]
    fn engines_on_several_threads_share_native_code() {
        std::thread::scope(|scope| {
            for thread in 0..4 {
                scope.spawn(move || {
                    for round in 0..30 {
                        let lua = make_engine().expect("engine");
                        let own = thread * 1000 + round;
                        let source = |n: i32| {
                            format!(
                                "local function f(a) local s = {n}.5 for i = 1, 10 do s += a * {n} end return s end
                                local t = 0 for i = 1, 50 do t = f(i) end return t"
                            )
                        };
                        for n in [round, own, round] {
                            let got: f64 = lua.load(source(n)).eval().expect("script");
                            let want = f64::from(n) + 0.5 + 500.0 * f64::from(n);
                            assert!((got - want).abs() < 1e-6, "{got} for {want}");
                        }
                    }
                });
            }
        });
    }
}
