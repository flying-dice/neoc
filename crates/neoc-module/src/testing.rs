//! The unit-test helpers every module repository uses (cargo feature `testing`), from its `src/*_tests.rs` with Luau
//! embedded (`cargo test --no-default-features --lib`, the kit's `coverage-units`).
//!
//! ```ignore
//! #[test]
//! fn the_declarations_are_the_ones_the_schema_generates() {
//!     neoc_module::testing::assert_declarations_current(&crate::schema(), "types/simd_json.d.luau");
//! }
//!
//! #[test]
//! fn every_function_has_a_doc_example_and_every_example_runs() {
//!     neoc_module::testing::run_doc_examples(&crate::schema(), crate::simd_json);
//! }
//! ```

use std::path::{Path, PathBuf};

use mlua::{Function, LightUserData, Lua, LuaSerdeExt, MultiValue, Table, Value};
use mlua_ir::ir::Ir;

/// What [`assert_declarations_current`] reads to write the declarations instead of comparing them.
pub const REGENERATE: &str = "NEOC_REGENERATE";

/// A Lua state set up as neoc gives one to a module: the array marker published in the registry under
/// [`ARRAY_METATABLE`](crate::ARRAY_METATABLE), as neoc publishes its own.
pub fn lua() -> Lua {
    let lua = Lua::new();
    lua.set_named_registry_value(crate::ARRAY_METATABLE, lua.array_metatable())
        .expect("a new Lua state takes a registry value");
    let suspending = lua.create_function(held).expect("a function");
    lua.set_named_registry_value(crate::wait::SUSPENDING, suspending)
        .expect("a new Lua state takes a registry value");
    lua
}

/// What makes functions that wait here ([`neoc_abi::SUSPENDING`]). There is no scheduler in a unit test, and one thread
/// waits at a time: the call holds it until the work is done.
fn held(lua: &Lua, (start, poll, _): (Function, Function, Option<Function>)) -> mlua::Result<Function> {
    struct Thread(std::thread::Thread);
    impl std::task::Wake for Thread {
        fn wake(self: std::sync::Arc<Self>) {
            self.0.unpark();
        }
    }
    let raise: Function = lua.load("local e = ...; error(e, 0)").set_name("=raise").into_function()?;
    lua.create_function(move |_, args: MultiValue| {
        let mut said: MultiValue = start.call(args)?;
        if matches!(said.pop_front(), Some(Value::Boolean(true))) {
            let state = said.pop_front().unwrap_or(Value::Nil);
            let waker = std::task::Waker::from(std::sync::Arc::new(Thread(std::thread::current())));
            loop {
                said = neoc_abi::waker::lend(&waker, |at| {
                    poll.call((LightUserData(at.cast_mut().cast()), &state))
                })?;
                match said.pop_front() {
                    Some(Value::Boolean(true)) => return Ok(said),
                    Some(Value::Boolean(false)) => std::thread::park(),
                    _ => break,
                }
            }
        }
        raise.call(said)
    })
}

/// Makes [`crate::moved`] work in `lua`, as neoc does: `make` makes the state each other thread gets, its `require`
/// included. The functions of `source`, loaded as `@script`, can be moved.
pub fn threads(lua: &Lua, source: &str, make: impl Fn() -> mlua::Result<Lua> + Send + Sync + 'static) {
    struct Threads<F>(F);
    impl<F: Fn() -> mlua::Result<Lua> + Send + Sync + 'static> neoc_moved::Host for Threads<F> {
        fn engine(&self) -> mlua::Result<Lua> {
            (self.0)()
        }
        fn load(&self, lua: &Lua, source: &[u8], name: &str) -> mlua::Result<Function> {
            let (own, through) = (lua.create_table()?, lua.create_table()?);
            through.raw_set("__index", lua.globals())?;
            own.set_metatable(Some(through))?;
            lua.load(source).set_name(name).set_environment(own).into_function()
        }
    }
    // as neoc compiles a script: a captured variable is refused by its name
    lua.set_compiler(mlua::chunk::Compiler::new().set_debug_level(2));
    neoc_moved::publish(lua, std::sync::Arc::new(Threads(make))).expect("a Lua state takes a registry value");
    neoc_moved::keep_source(lua, "@script", source.as_bytes()).expect("a Lua state takes a registry value");
}

/// Tells [`threads`] how a state's `require` gives a native module: by this name, asked for in this chunk.
///
/// # Errors
/// Out of memory.
pub fn keep_module(lua: &Lua, module: &Value, name: &str, chunk: &str) -> mlua::Result<()> {
    neoc_moved::keep_module(lua, module, name, chunk, false)
}

/// The luau-lsp declarations the schema generates: what `types/<name>.d.luau` holds.
pub fn declarations(schema: &Ir) -> String {
    mlua_ir_gen::luau::file(schema)
}

/// Fails unless the committed declarations at `path` (relative to the crate, `types/<name>.d.luau`) are the ones the
/// schema generates, naming the command that regenerates them. With `NEOC_REGENERATE=1` it writes them instead.
pub fn assert_declarations_current(schema: &Ir, path: impl AsRef<Path>) {
    compare_declarations(schema, &in_crate(path.as_ref()));
}

fn compare_declarations(schema: &Ir, path: &Path) {
    let generated = declarations(schema);
    if std::env::var_os(REGENERATE).is_some_and(|v| !v.is_empty()) {
        std::fs::write(path, &generated).expect("the declarations can be written");
        return;
    }
    let committed = std::fs::read_to_string(path).unwrap_or_default();
    if let Some(line) = first_difference(&committed, &generated) {
        panic!(
            "{} is not what the schema generates (first difference at line {line}): regenerate it with \
             {REGENERATE}=1 cargo test --no-default-features --lib, and commit it",
            path.display()
        );
    }
}

/// Fails unless every function of every module in the schema has a ```` ```luau ```` example in its doc comment, and
/// runs every example (functions', types' and methods') in a fresh [`lua`] whose `require` returns the module table
/// `open` builds.
pub fn run_doc_examples(schema: &Ir, open: fn(&Lua) -> mlua::Result<Table>) {
    let examples = mlua_ir_gen::examples(schema);
    let missing: Vec<String> = schema
        .modules
        .iter()
        .flat_map(|module| {
            module.functions.iter().map(move |function| format!("{}.{}", module.name, function.name))
        })
        .filter(|name| !examples.iter().any(|example| &example.source == name))
        .collect();
    assert!(
        missing.is_empty(),
        "every function needs a ```luau example in its doc comment: {}",
        missing.join(", ")
    );
    for example in &examples {
        let lua = lua();
        let module = open(&lua).unwrap_or_else(|e| panic!("the module does not open: {e}"));
        let require = lua.create_function(move |_, _: String| Ok(module.clone())).expect("a function");
        lua.globals().set("require", require).expect("a global");
        lua.load(&example.code)
            .exec()
            .unwrap_or_else(|e| panic!("the example of {} fails: {e}", example.source));
    }
}

fn in_crate(path: &Path) -> PathBuf {
    match std::env::var_os("CARGO_MANIFEST_DIR") {
        Some(dir) if path.is_relative() => Path::new(&dir).join(path),
        _ => path.to_owned(),
    }
}

/// The 1-based line where the texts first differ, if they do.
fn first_difference(a: &str, b: &str) -> Option<usize> {
    if a == b {
        return None;
    }
    let same = a.lines().zip(b.lines()).take_while(|(x, y)| x == y).count();
    Some(same + 1)
}

#[cfg(test)]
#[path = "testing_tests.rs"]
mod tests;
