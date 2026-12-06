//! The helpers on a module of their own.

use super::*;

#[mlua_ir::module("testing_fixture")]
pub mod fixture {
    /// `a` plus `b`.
    ///
    /// ```luau
    /// assert(testing_fixture.add(1, 2) == 3)
    /// ```
    pub fn add(a: f64, b: f64) -> f64 {
        a + b
    }
}

#[mlua_ir::module("testing_undocumented")]
pub mod undocumented {
    /// Nothing, with no example.
    pub fn nothing() {}
}

#[mlua_ir::module("testing_failing")]
pub mod failing {
    /// Fails its example.
    ///
    /// ```luau
    /// assert(testing_failing.no() == "yes")
    /// ```
    pub fn no() -> String {
        "no".into()
    }
}

fn only(name: &str) -> Ir {
    let mut ir = mlua_ir::schema("0.0.0");
    ir.modules.retain(|m| m.name == name);
    ir
}

fn fails(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let panic = std::panic::catch_unwind(f).expect_err("it fails");
    panic.downcast_ref::<String>().cloned().unwrap_or_default()
}

#[test]
fn lua_publishes_the_array_marker_as_neoc_does() {
    let lua = lua();
    let marker: mlua::Table = lua.named_registry_value(crate::ARRAY_METATABLE).unwrap();
    assert_eq!(marker, lua.array_metatable());
}

#[test]
fn doc_examples_run_and_every_function_has_one() {
    run_doc_examples(&only("testing_fixture"), fixture::__mlua_ir_install);
    let missing = fails(|| run_doc_examples(&only("testing_undocumented"), undocumented::__mlua_ir_install));
    assert!(missing.contains("testing_undocumented.nothing"), "{missing}");
    let failing = fails(|| run_doc_examples(&only("testing_failing"), failing::__mlua_ir_install));
    assert!(failing.contains("the example of testing_failing.no fails"), "{failing}");
    let unopened =
        fails(|| run_doc_examples(&only("testing_fixture"), |_| Err(mlua::Error::runtime("closed"))));
    assert!(unopened.contains("does not open: runtime error: closed"), "{unopened}");
}

#[test]
#[allow(unsafe_code)] // set_var/remove_var of a variable only this test's own calls read, on this thread
fn declarations_are_compared_regenerated_and_their_difference_named() {
    let dir = std::env::temp_dir().join(format!("neoc-module-testing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("fixture.d.luau");
    let schema = only("testing_fixture");
    std::fs::write(&path, "-- stale\n").unwrap();
    let stale = fails(|| assert_declarations_current(&only("testing_fixture"), dir.join("fixture.d.luau")));
    assert!(stale.contains("first difference at line 1") && stale.contains("NEOC_REGENERATE=1"), "{stale}");
    // SAFETY: the variable is read only by this test's own calls, which run on this thread.
    unsafe { std::env::set_var(REGENERATE, "1") };
    assert_declarations_current(&schema, &path);
    unsafe { std::env::remove_var(REGENERATE) };
    assert_declarations_current(&schema, &path);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), declarations(&schema));
    assert_eq!(
        in_crate(Path::new("types/x.d.luau")),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("types/x.d.luau")
    );
    assert_eq!(first_difference("a\nb\n", "a\nc\n"), Some(2));
    std::fs::remove_dir_all(&dir).unwrap();
}
