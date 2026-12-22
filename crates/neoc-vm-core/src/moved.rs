//! What [`neoc_moved`] needs of the runtime: a VM that is offered what the script's is, and a chunk loaded in it.

use std::sync::Arc;

use mlua::{Function, Lua};

use crate::engine::{WorkerEngineFn, load_source, module_environment, worker_engine};
use crate::lifecycle::Life;
use crate::luau_require::note_file;

struct Host {
    make: WorkerEngineFn,
    life: Life,
}

impl neoc_moved::Host for Host {
    fn engine(&self) -> mlua::Result<Lua> {
        (self.make)(self.life.clone())
    }

    fn load(&self, lua: &Lua, source: &[u8], name: &str) -> mlua::Result<Function> {
        let globals = if let Some(own) = module_environment(lua)? {
            own
        } else {
            let (own, through) = (lua.create_table()?, lua.create_table()?);
            through.raw_set("__index", lua.globals())?;
            own.set_metatable(Some(through))?;
            own
        };
        note_file(lua, &globals, name.strip_prefix('@').unwrap_or(name))?;
        load_source(lua, source).set_name(name).set_environment(globals).into_function()
    }
}

/// Lets the native modules of this engine call its functions from other threads. After whatever changes what a worker
/// of the engine is offered.
pub(crate) fn publish(lua: &Lua) -> mlua::Result<()> {
    let Some(make) = worker_engine(lua) else { return Ok(()) };
    neoc_moved::publish(lua, Arc::new(Host { make, life: Life::of(lua) }))
}
