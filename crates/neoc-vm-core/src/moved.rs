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

use mlua::{AnyUserData, Function, LightUserData, Lua, Table, UserData};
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
    driven: Table,
    running: Function,
    poll: Function,
}

impl Home {
    pub(crate) fn of(lua: &Lua) -> Option<Self> {
        lua.app_data_ref::<Self>().map(|home| home.clone())
    }

    fn new(lua: &Lua, runtime: Handle, inside: Inside) -> mlua::Result<Self> {
        let driven = lua.named_registry_value(neoc_abi::DRIVEN)?;
        let running = crate::engine::built_ins(lua)?.get::<Table>("coroutine")?.get("running")?;
        let poll = lua.create_function(|_, (waker, work): (Option<LightUserData>, AnyUserData)| {
            let work = work.borrow::<Work>()?;
            let Some(at) = waker else {
                work.0.release();
                return Ok(true);
            };
            // SAFETY: whoever resumes a coroutine in `driven` gives the address of a waker valid until this returns.
            let done = unsafe {
                neoc_abi::waker::lent(at.0.cast_const().cast(), |waker| {
                    work.0.poll(&mut Context::from_waker(waker))
                })
            };
            Ok(done)
        })?;
        Ok(Self { runtime, inside, driven, running, poll })
    }
}

/// The home of the engine, if the coroutine that is running is one a library's call resumes.
pub(crate) fn driven(lua: &Lua) -> Option<Home> {
    let home = lua.app_data_ref::<Home>()?;
    let thread = home.running.call::<Option<mlua::Thread>>(()).ok()??;
    let is = home.driven.raw_get::<Option<bool>>(thread).ok()??;
    is.then(|| home.clone())
}

/// What a host call does while a library's call goes on with it.
pub(crate) trait Going: Send + Sync {
    /// True when there is no more to wait for.
    fn poll(&self, cx: &mut Context<'_>) -> bool;
    fn release(&self);
}

struct Work(Arc<dyn Going>);
impl UserData for Work {}

/// Waits in a coroutine that a library's call resumes: that call goes on with `work`, on its own thread.
pub(crate) async fn wait_driven(lua: Lua, home: Home, work: Arc<dyn Going>) -> mlua::Result<()> {
    let work = lua.create_userdata(Work(work))?;
    let waits = LightUserData(neoc_abi::WAITS as *mut _);
    lua.yield_with::<mlua::MultiValue>((waits, home.poll, work)).await.map(drop)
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
        match Home::new(lua, runtime.clone(), inside) {
            Ok(home) => _ = lua.set_app_data(home),
            Err(error) => tracing::error!(error = %error, "coroutines in this VM will not be gone on with"),
        }
    }
}

/// Lets the native modules of this engine call its functions from other threads. After whatever changes what a worker
/// of the engine is offered.
pub(crate) fn publish(lua: &Lua) -> mlua::Result<()> {
    let Some(make) = worker_engine(lua) else { return Ok(()) };
    neoc_moved::publish(lua, Arc::new(Host { make, life: Life::of(lua), runtime: OnceLock::new() }))
}

#[cfg(test)]
#[path = "moved_tests.rs"]
mod tests;
