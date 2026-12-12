//! `neocloud:node`: which server node, app and revision a script runs on. An app is never told its namespace
//! (decision 043): `app()` is the bare name.

use super::context;
use neoc_vm::mlua::{self, Lua};

#[mlua_ir::module("neocloud:node")]
pub mod api {
    use super::{Lua, context, mlua};

    /// The node running this VM.
    pub fn name(lua: &Lua) -> mlua::Result<String> {
        Ok(context(lua)?.platform.node.clone())
    }

    /// The app's name within its namespace (never qualified).
    pub fn app(lua: &Lua) -> mlua::Result<String> {
        Ok(neocloud_domain::app::bare(&context(lua)?.app).to_owned())
    }

    /// The revision this VM runs.
    pub fn revision(lua: &Lua) -> mlua::Result<String> {
        Ok(context(lua)?.revision.clone())
    }
}
