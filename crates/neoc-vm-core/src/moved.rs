//! What [`neoc_moved`] needs of the runtime: a VM that is offered what the script's is, a chunk loaded in it, and
//! something that goes on with the coroutines a script leaves waiting there.
//!
//! Threads of a library take turns in such a VM, and neoc's runtime is not theirs. The VM's scheduler is driven by a
//! loop on neoc's runtime all the same, whose steps are visits like any other ([`Home`]). The coroutine a library's call
//! resumes itself is the exception: it hands what it waits for to that call ([`wait_driven`]).

// a waker crosses from the module as an address
#![allow(unsafe_code)]

use std::sync::{Arc, OnceLock};
use std::task::Context;

use mlua::{Function, Lua};
use neoc_abi::Drive;
use neoc_moved::Inside;
use tokio::runtime::Handle;

use crate::engine::{WorkerEngineFn, load_on, load_source, module_environment, worker_engine};
use crate::lifecycle::Life;
use crate::luau_require::note_file;

struct Host {
    make: WorkerEngineFn,
    life: Life,
    /// The runtime the script runs on.
    runtime: OnceLock<Handle>,
}

/// Kept with an engine that a library's threads take turns in.
#[derive(Clone)]
pub(crate) struct Home {
    pub(crate) runtime: Handle,
    pub(crate) inside: Inside,
}

impl Home {
    pub(crate) fn of(lua: &Lua) -> Option<Self> {
        lua.app_data_ref::<Self>().map(|home| home.clone())
    }
}

/// What the running coroutine waits with, if a library's call resumed it.
fn drive(lua: &Lua) -> Option<&Drive> {
    let mut data = std::ptr::null_mut();
    // SAFETY: only looks, and leaves the stack as it was. Whoever sets thread data has something at least a word long
    // there, and does not look at a `Drive` until the coroutine is back.
    unsafe {
        lua.exec_raw::<()>((), |state| data = mlua::ffi::lua_getthreaddata(state)).ok()?;
        Drive::at(data)
    }
}

/// The home of the engine, if the coroutine that is running is one a library's call resumes.
pub(crate) fn driven(lua: &Lua) -> Option<Home> {
    let home = lua.app_data_ref::<Home>()?;
    drive(lua).map(|_| home.clone())
}

/// What a host call does while a library's call goes on with it.
pub(crate) trait Going: Send + Sync {
    /// True when there is no more to wait for.
    fn poll(&self, cx: &mut Context<'_>) -> bool;
    fn release(&self);
}

/// Waits in a coroutine that a library's call resumes: that call goes on with `work`, on its own thread.
pub(crate) async fn wait_driven(lua: Lua, work: Arc<dyn Going>) -> mlua::Result<()> {
    loop {
        {
            let over = || mlua::Error::runtime(neoc_abi::NOT_YOURS);
            let drive = drive(&lua).ok_or_else(over)?;
            if drive.waker.is_null() {
                work.release();
                if !drive.waits.replace(true) {
                    return Err(mlua::Error::runtime(neoc_abi::GIVEN_UP));
                }
            } else {
                // SAFETY: whoever resumed the coroutine gives the address of a waker that is valid until it is back.
                let done = unsafe {
                    neoc_abi::waker::lent(drive.waker, |waker| work.poll(&mut Context::from_waker(waker)))
                };
                if done {
                    return Ok(());
                }
            }
            drive.waits.set(true);
        }
        lua.yield_with::<()>(()).await?;
    }
}

impl neoc_moved::Host for Host {
    fn during(&self, visit: &mut dyn FnMut()) {
        // a call asks once what it waits for, there and then: a timer or a socket needs the runtime for that
        let _runtime = self.runtime.get().map(Handle::enter);
        visit();
    }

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
        load_on(lua, globals, load_source(lua, source).set_name(name))
    }

    fn moving(&self) {
        if let Ok(runtime) = Handle::try_current() {
            let _known = self.runtime.set(runtime);
        }
    }

    fn joined(&self, lua: &Lua, inside: Inside) {
        // without a runtime nothing goes on with what waits, as in the script's own engine
        let Some(runtime) = self.runtime.get() else { return };
        lua.set_app_data(Home { runtime: runtime.clone(), inside });
    }
}

/// Lets the native modules of this engine call its functions from other threads. After whatever changes what a worker
/// of the engine is offered.
pub fn publish(lua: &Lua) -> mlua::Result<()> {
    let Some(make) = worker_engine(lua) else { return Ok(()) };
    neoc_moved::publish(lua, Arc::new(Host { make, life: Life::of(lua), runtime: OnceLock::new() }))
}

#[cfg(test)]
#[path = "moved_tests.rs"]
mod tests;
