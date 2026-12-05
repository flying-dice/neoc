//! `neocloud:cron`: the schedule handler.

use super::context;
use mlua_ir::Callback;
use neoc_vm::mlua::{self, Lua};

#[mlua_ir::module("neocloud:cron")]
pub mod api {
    use super::{Callback, Lua, context, mlua};

    /// Run on the app's `crons`: `fn(cron, scheduled_time)`; exactly one node runs each occurrence.
    pub fn on_schedule(
        lua: &Lua,
        handler: Callback<fn(cron: String, scheduled_time: i64)>,
    ) -> mlua::Result<()> {
        context(lua)?.handlers.lock().schedule = Some(handler.into_function());
        Ok(())
    }
}
