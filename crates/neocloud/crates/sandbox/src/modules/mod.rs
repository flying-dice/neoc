//! The platform API apps `require`: `neocloud:http`, `neocloud:kv`, `neocloud:cache`, `neocloud:sql`,
//! `neocloud:queue`, `neocloud:cron`, `neocloud:env` and `neocloud:node`, one file each. Each is also named
//! `@neocloud/<name>` (`@neocloud/http`): the app's `require` and `neocloud_domain::apis::canonical` read the two as one
//! module, and the stored form stays `neocloud:<name>` until NEOC-751 reaches storage.
//!
//! Each is an mlua-ir module like neoc's own, so its Luau declarations come from this Rust. They are
//! **reference-first**: a payload never turns into Lua tables.
//! - **requests** are a `Request` handle, read by field and method (`req.method`, `req:header("x")`, `req:json()`);
//! - **JSON values** (KV values, message bodies, SQL rows, cache maps and lists) come back as `@neoc/json` handles
//!   onto one Rust-held document, with scalars as plain values;
//! - **writes** take a handle or plain data.
//!
//! A table is built only when the script asks for one (`to_table()` on a handle).
//!
//! Every module finds its app in the VM (`AppContext`, one per VM), so the same module code serves every app.
//! The ported modules (kv, sql, queue) keep their calls in one scope-taking helper each: the module function passes
//! the app's own scope, a bound handle (`Bound`) passes the scope it resolved to.

#![allow(
    clippy::needless_pass_by_value,
    clippy::disallowed_methods,
    clippy::unused_async,
    clippy::unused_self,
    clippy::trivially_copy_pass_by_ref,
    clippy::module_name_repetitions
)]

mod bound;
mod cache;
mod cron;
mod env;
mod http;
mod kv;
mod node;
mod queue;
mod sql;

pub use http::{Body, Request, Response};
pub use queue::Message;

use crate::{Platform, Resources};
use mlua_ir::IntoLuaRet as _;
use neoc_vm::mlua::{self, Function, Lua};
use neoc_vm_lib_json::json::Node;
use neocloud_domain::{bundle::Kind, resource::Resolved};
use parking_lot::Mutex;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

/// The platform modules, for the allowlist.
pub const PLATFORM: &[&str] = &[
    "neocloud:http",
    "neocloud:kv",
    "neocloud:cache",
    "neocloud:sql",
    "neocloud:queue",
    "neocloud:cron",
    "neocloud:env",
    "neocloud:node",
];

/// What the app's entry registered.
#[derive(Default)]
pub struct Handlers {
    pub request: Option<Arc<Function>>,
    pub schedule: Option<Function>,
    pub messages: HashMap<String, Function>,
    pub exports: HashMap<String, Function>,
}

/// One VM's app: what every platform function reaches through `lua.app_data_ref`.
pub struct AppContext {
    pub app: String,
    pub revision: String,
    pub platform: Arc<Platform>,
    pub handlers: Mutex<Handlers>,
    /// Variables, then secrets (a secret wins a name clash).
    pub env: BTreeMap<String, String>,
    /// The app's bindings, resolved when the VM loaded.
    pub bindings: neocloud_domain::bindings::Table,
    pub resources: Resources,
}

impl AppContext {
    /// A binding of the given kind, or a script error saying why it can't be used.
    pub fn binding(&self, name: &str, kind: neocloud_domain::bundle::Kind) -> mlua::Result<Resolved> {
        match self.bindings.get(name) {
            None => Err(mlua::Error::runtime(format!(
                "no historical binding {name}: allowlist the resource URI and import it with require"
            ))),
            Some(Err(reason)) => Err(mlua::Error::runtime(format!("binding {name}: {reason}"))),
            Some(Ok(resolved)) if resolved.uri.kind != kind => Err(mlua::Error::runtime(format!(
                "binding {name} is a {}, not a {}",
                resolved.uri.kind.word(),
                kind.word()
            ))),
            Some(Ok(resolved)) => Ok(resolved.clone()),
        }
    }
}

pub fn context(lua: &Lua) -> mlua::Result<Arc<AppContext>> {
    lua.app_data_ref::<Arc<AppContext>>()
        .map(|ctx| Arc::clone(&ctx))
        .ok_or_else(|| mlua::Error::runtime("the neocloud platform API is only available in an app's VM"))
}

pub(crate) fn port_error(error: anyhow::Error) -> mlua::Error {
    mlua::Error::runtime(error.to_string())
}

/// A JSON value as a script sees it: scalars as values, containers as `@neoc/json` handles, `null` as `nil`.
pub fn json_handle(value: Value) -> Option<Node> {
    Node::root(value)
}

pub(crate) fn resource_handle(
    lua: &Lua,
    ctx: Arc<AppContext>,
    resolved: Resolved,
) -> mlua::Result<mlua::Value> {
    let kind = resolved.uri.kind;
    let handle = Arc::new(bound::Bound::resource(ctx, resolved));
    match kind {
        Kind::Kv => kv::KvNamespace { inner: handle }.into_lua_ret(lua, "neocloud:kv.KvNamespace"),
        Kind::Sql => sql::SqlDatabase { inner: handle }.into_lua_ret(lua, "neocloud:sql.SqlDatabase"),
        Kind::Queue => {
            queue::QueueProducer { inner: handle }.into_lua_ret(lua, "neocloud:queue.QueueProducer")
        }
        // the caller imports an `ipc://` URI as a function and never asks for a handle
        Kind::Ipc => Err(mlua::Error::runtime("an ipc:// URI imports a function, not a resource handle")),
    }
}
