//! `neocloud:node`: which server node, app and revision a script runs on.

use super::context;
use neoc_vm::mlua::{self, Lua};

#[mlua_ir::module("neocloud:node")]
pub mod api {
    use super::{Lua, context, mlua};

    /// The node running this VM.
    pub fn name(lua: &Lua) -> mlua::Result<String> {
        Ok(context(lua)?.platform.node.clone())
    }

    /// The app's name.
    pub fn app(lua: &Lua) -> mlua::Result<String> {
        Ok(context(lua)?.app.clone())
    }

    /// The revision this VM runs.
    pub fn revision(lua: &Lua) -> mlua::Result<String> {
        Ok(context(lua)?.revision.clone())
    }
}
