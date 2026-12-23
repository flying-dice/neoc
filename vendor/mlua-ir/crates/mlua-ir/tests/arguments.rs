//! How a call's arguments are read: straight from the stack up to 15 of them, from a list beyond, and to a script the same.

#[mlua_ir::module("test:arguments")]
pub mod arguments {
    use mlua_ir::{Object, Variadic};

    /// 0 arguments, as they came.
    #[allow(clippy::too_many_arguments)]
    pub fn of_0() -> Vec<i64> {
        vec![]
    }

    /// 15 arguments, as they came.
    #[allow(clippy::too_many_arguments)]
    pub fn of_15(a1: i64, a2: i64, a3: i64, a4: i64, a5: i64, a6: i64, a7: i64, a8: i64, a9: i64, a10: i64, a11: i64, a12: i64, a13: i64, a14: i64, a15: i64) -> Vec<i64> {
        vec![a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15]
    }

    /// 16 arguments, as they came.
    #[allow(clippy::too_many_arguments)]
    pub fn of_16(a1: i64, a2: i64, a3: i64, a4: i64, a5: i64, a6: i64, a7: i64, a8: i64, a9: i64, a10: i64, a11: i64, a12: i64, a13: i64, a14: i64, a15: i64, a16: i64) -> Vec<i64> {
        vec![a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16]
    }

    /// 2 arguments and any more, as they came.
    #[allow(clippy::too_many_arguments)]
    pub fn with_rest(a1: i64, a2: i64, rest: Variadic<i64>) -> Vec<i64> {
        vec![a1, a2].into_iter().chain(rest.0).collect()
    }

    /// Something to call methods on.
    #[derive(Clone, Object)]
    pub struct Thing;

    #[mlua_ir::object]
    impl Thing {
        /// One.
        pub fn new() -> Thing {
            Thing
        }

        /// `a`, and `b` if it is given.
        pub fn both(&self, a: i64, b: Option<i64>) -> Vec<i64> {
            std::iter::once(a).chain(b).collect()
        }
    }
}

use mlua_ir::FromLuaArg;

fn run(code: &str) -> mlua::Result<String> {
    let lua = mlua::Lua::new();
    mlua_ir::install(&lua)?;
    lua.load(format!("local m = require('test:arguments') local function s(t) return table.concat(t, ' ') end {code}")).eval()
}

fn refused(code: &str, expected: &str) {
    let error = run(code).expect_err(code).to_string();
    assert!(error.contains(expected), "`{code}` said: {error}");
}

fn numbers(n: usize) -> String {
    (1..=n).map(|i| i.to_string()).collect::<Vec<_>>().join(", ")
}

#[test]
fn as_many_as_it_takes_arrive_in_order() {
    assert_eq!(run("return s(m.of_0())").unwrap(), "");
    for n in [15, 16] {
        assert_eq!(run(&format!("return s(m.of_{n}({}))", numbers(n))).unwrap(), numbers(n).replace(',', ""));
    }
    assert_eq!(run("return s(m.with_rest(1, 2))").unwrap(), "1 2");
    assert_eq!(run("return s(m.with_rest(1, 2, 3, 4))").unwrap(), "1 2 3 4");
    assert_eq!(run("return s(m.Thing.new():both(1)) .. ',' .. s(m.Thing.new():both(1, nil)) .. ',' .. s(m.Thing.new():both(1, 2))").unwrap(), "1,1,1 2");
}

#[test]
fn too_many_too_few_and_the_wrong_kind_are_refused_by_place_and_name() {
    refused("m.of_0(1)", "test:arguments.of_0: takes 0 arguments, got more");
    for n in [15, 16] {
        refused(&format!("m.of_{n}({}, 1)", numbers(n)), &format!("of_{n}: takes {n} arguments, got more"));
        refused(&format!("m.of_{n}({}, nil)", numbers(n)), &format!("of_{n}: takes {n} arguments, got more"));
        refused(&format!("m.of_{n}({})", numbers(n - 1)), &format!("argument #{n} 'a{n}'"));
        refused(&format!("m.of_{n}('x')"), "argument #1 'a1'");
    }
    refused("m.with_rest(1, 2, 3, 'x')", "argument #4 'rest'");
    refused("m.Thing.new():both(1, 2, 3)", "both: takes 2 arguments, got more");
}

#[test]
fn an_object_refuses_what_it_would_not_be_read_from() {
    let lua = mlua::Lua::new();
    mlua_ir::install(&lua).unwrap();
    for (code, refuses) in [("m.Thing.new()", false), ("1", true), ("'Thing'", true), ("{}", true), ("newproxy()", true)] {
        let value: mlua::Value = lua.load(format!("local m = require('test:arguments') return {code}")).eval().unwrap();
        assert_eq!(arguments::Thing::refuses(&value), refuses, "{code}");
        assert_eq!(arguments::Thing::from_lua_arg(value, &lua).is_err(), refuses, "{code}");
    }
    // a plain type refuses by the kind of value alone: that a number is too big, or text is not UTF-8, is found by reading it
    let kinds = ["nil", "true", "1", "1.5", "'1'", "{}", "print"].map(|code| lua.load(code).eval::<mlua::Value>().unwrap());
    let refused = |refuses: fn(&mlua::Value) -> bool| kinds.each_ref().map(|value| u8::from(refuses(value)));
    assert_eq!(refused(bool::refuses), [1, 0, 1, 1, 1, 1, 1]);
    assert_eq!(refused(u8::refuses), [1, 1, 0, 0, 1, 1, 1]);
    assert_eq!(refused(f64::refuses), [1, 1, 0, 0, 1, 1, 1]);
    assert_eq!(refused(String::refuses), [1, 1, 1, 1, 0, 1, 1]);
    assert_eq!(refused(Option::<String>::refuses), [0, 1, 1, 1, 0, 1, 1]);
    assert_eq!(refused(Vec::<u8>::refuses), [1, 1, 1, 1, 1, 0, 1]);
    assert!(!<()>::refuses(&mlua::Value::Boolean(true)), "nothing is said of a type that does not know");
}
