//! `#[shared]`: several methods that are one piece of code, each with its own names.

#[mlua_ir::module("test:rows")]
pub mod rows {
    use mlua_ir::Object;

    #[derive(Clone, Object)]
    pub struct Pair {
        a: i64,
        b: i64,
    }

    #[mlua_ir::object]
    impl Pair {
        #[shared(("doubled", "Twice it.", twice, ["n"]), ("next", "One more.", more, ["count"]),)]
        pub fn __shared_0(n: i64, f: fn(i64) -> i64) -> Pair {
            Pair { a: f(n), b: n }
        }
        #[shared(("first", "The first, and more.", first, ["plus"]), ("second", "", second, ["added"]))]
        pub fn __shared_1(&self, n: i64, f: fn(&Pair, i64) -> i64) -> i64 {
            f(self, n)
        }
        /// One with code of its own.
        pub fn sum(&self) -> i64 {
            self.a + self.b
        }
    }

    fn twice(n: i64) -> i64 {
        n * 2
    }
    fn more(n: i64) -> i64 {
        n + 1
    }
    fn first(p: &Pair, n: i64) -> i64 {
        p.a + n
    }
    fn second(p: &Pair, n: i64) -> i64 {
        p.b + n
    }
}

fn module() -> &'static mlua_ir::ModuleEntry {
    mlua_ir::modules().into_iter().find(|m| m.name == "test:rows").unwrap()
}

#[test]
fn each_row_calls_its_own_function() {
    let lua = mlua::Lua::new();
    lua.globals().set("M", (module().install)(&lua).unwrap()).unwrap();
    let got: Vec<i64> = lua
        .load("local d, n = M.Pair.doubled(5), M.Pair.next(5) return { d:first(1), d:second(1), n:first(0), n:second(0), d:sum() }")
        .eval()
        .unwrap();
    assert_eq!(got, [11, 6, 6, 5, 15]);
}

#[test]
fn what_goes_wrong_is_said_with_the_names_of_the_row() {
    let lua = mlua::Lua::new();
    lua.globals().set("M", (module().install)(&lua).unwrap()).unwrap();
    for (code, op, name) in [
        ("M.Pair.doubled('x')", "Pair.doubled", "'n'"),
        ("M.Pair.next('x')", "Pair.next", "'count'"),
        ("M.Pair.next(1):first('x')", "Pair:first", "'plus'"),
        ("M.Pair.next(1):second('x')", "Pair:second", "'added'"),
    ] {
        let e = lua.load(code).exec().unwrap_err().to_string();
        assert!(e.contains(op) && e.contains(name), "{code}: {e}");
    }
}

#[test]
fn each_row_is_described_by_itself() {
    let ir = mlua_ir::schema("0");
    let pair = ir.types.iter().find(|t| t.name.ends_with("Pair")).unwrap_or_else(|| panic!("{:?}", ir.types.iter().map(|t| &t.name).collect::<Vec<_>>()));
    let json = serde_json::to_value(pair).unwrap().to_string();
    for word in ["doubled", "Twice it.", "next", "One more.", "count", "first", "second", "added", "sum"] {
        assert!(json.contains(&format!("\"{word}\"")), "{word} in {json}");
    }
    assert!(!json.contains("__shared"), "{json}");
}
