//! `neocloud:env`: variables and secrets.

use super::context;
use neoc_vm::mlua::{self, Lua};

#[mlua_ir::module("neocloud:env")]
pub mod api {
    use super::{Lua, context, mlua};

    /// A variable or secret by name, or `nil`.
    pub fn get(lua: &Lua, name: String) -> mlua::Result<Option<String>> {
        Ok(context(lua)?.env.get(&name).cloned())
    }
}
