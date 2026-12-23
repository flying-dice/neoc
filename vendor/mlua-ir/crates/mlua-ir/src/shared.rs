//! `#[shared(...)]`: functions that differ only in which Rust function they call. Their code is compiled once; each is a
//! row of a table, with its names and a pointer to what it calls.

use mlua::{FromLuaMulti, IntoLuaMulti, Lua, Table};

use crate::host::Call;
use crate::ir::{Function, Param, Returns, Ty};
use crate::registry::Registry;

pub struct Row<F: 'static> {
    pub name: &'static str,
    pub doc: &'static str,
    /// The names of the arguments, as each function has its own.
    pub args: &'static [&'static str],
    pub call: Call,
    pub f: F,
}

/// One function into a table. The name of the function is all that the code of this depends on, beside its arguments and
/// results: it is the same for every type of object.
pub fn put<A: FromLuaMulti + 'static, R: IntoLuaMulti + 'static>(lua: &Lua, table: &Table, name: &str, f: fn(&Lua, A) -> mlua::Result<R>) -> mlua::Result<()> {
    table.raw_set(name, lua.create_function(f)?)
}

/// A function that is given to mlua by itself.
pub fn function<A: FromLuaMulti + 'static, R: IntoLuaMulti + 'static>(lua: &Lua, f: fn(&Lua, A) -> mlua::Result<R>) -> mlua::Result<mlua::Function> {
    lua.create_function(f)
}

/// What mlua is given for a row. Boxed, so that mlua's part does not depend on what the row points to.
type Boxed<A, R> = Box<dyn Fn(&Lua, A) -> mlua::Result<R> + Send>;

/// One function for each row, all of them running `body`.
pub fn put_rows<A: FromLuaMulti + 'static, R: IntoLuaMulti + 'static, F: Sync>(
    lua: &Lua,
    table: &Table,
    rows: &'static [Row<F>],
    body: fn(&Lua, A, &'static Row<F>) -> mlua::Result<R>,
) -> mlua::Result<()> {
    rows.iter().try_for_each(|row| put_boxed(lua, table, row.name, Box::new(move |lua, args| body(lua, args, row))))
}

#[inline(never)]
fn put_boxed<A: FromLuaMulti + 'static, R: IntoLuaMulti + 'static>(lua: &Lua, table: &Table, name: &str, f: Boxed<A, R>) -> mlua::Result<()> {
    table.raw_set(name, lua.create_function(f)?)
}

/// What says a function's description. Constant, and read by one function, so that a function costs data and not code.
pub struct Told {
    pub name: &'static str,
    pub doc: &'static [&'static str],
    /// What describes each argument, its name, and the names in its signature where it is a callback.
    #[allow(clippy::type_complexity)]
    pub params: &'static [(fn(&mut Registry, &str, &[&str]) -> Param, &'static str, &'static [&'static str])],
    pub returns: fn(&mut Registry) -> Returns,
    pub raises: fn(&mut Registry) -> Option<Ty>,
    pub is_async: bool,
}

pub fn told(reg: &mut Registry, all: &[Told]) -> Vec<Function> {
    all.iter()
        .map(|t| Function {
            name: t.name.to_owned(),
            doc: crate::doc(t.doc),
            params: t.params.iter().map(|(param, name, names)| param(reg, name, names)).collect(),
            returns: (t.returns)(reg),
            raises: (t.raises)(reg),
            is_async: t.is_async,
        })
        .collect()
}

/// The description of each, from that of the one they share.
pub fn rows<F>(reg: &mut Registry, one: &Told, rows: &[Row<F>]) -> Vec<Function> {
    let one = told(reg, std::slice::from_ref(one)).remove(0);
    rows.iter().map(|row| named_as(&one, row.name, row.doc, row.args)).collect()
}

fn named_as(one: &Function, name: &str, doc: &str, args: &[&str]) -> Function {
    let mut f = one.clone();
    f.name = name.to_owned();
    f.doc = crate::doc(&[doc]);
    for (param, name) in f.params.iter_mut().zip(args) {
        param.name = (*name).to_owned();
    }
    f
}
