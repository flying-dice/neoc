//! Importing platform resources into an app's Lua state.

use crate::modules::{AppContext, resource_handle};
use mlua_ir::IntoLuaRet as _;
use neoc_vm::{
    lifecycle::{Role, async_function, idle},
    mlua::{self, Lua, LuaSerdeExt as _, MultiValue, Value as LuaValue},
};
use neoc_vm_lib_json::json::{Array, Node, Object};
use neocloud_domain::{
    bundle::{Bundle, Kind},
    resource::{Resolved, Uri, grant, matches},
};
use serde_json::Value;
use std::{future::Future, pin::Pin, sync::Arc};

pub type ResourceResult<'a, T> = Pin<Box<dyn Future<Output = anyhow::Result<T>> + Send + 'a>>;

/// The runtime resolves other apps' active resources and executes their exports.
pub trait ResourceHost: Send + Sync {
    fn resolve<'a>(&'a self, consumer: &'a str, uri: &'a Uri) -> ResourceResult<'a, Resolved>;

    fn invoke<'a>(
        self: Arc<Self>,
        consumer: &'a str,
        uri: &'a Uri,
        args: Vec<Value>,
    ) -> ResourceResult<'a, Vec<Value>>;
}

/// The resource declarations and permissions for this VM's revision, including previews.
pub struct Resources {
    pub bundle: Arc<Bundle>,
    pub host: Arc<dyn ResourceHost>,
    /// The admitted `.app.ntar` the revision runs from, when it came in one: its files are the app's file system and its
    /// native libraries load when granted. `None` for every other revision.
    pub carried: Option<Arc<crate::ntar::Carried>>,
}

impl AppContext {
    pub(crate) async fn resolve_resource(&self, uri: &Uri) -> mlua::Result<Resolved> {
        if !self.resources.bundle.resource_allowlist.iter().any(|pattern| matches(pattern, uri)) {
            return Err(mlua::Error::runtime(format!(
                "{uri} isn't in {app}'s resource_allowlist",
                app = self.app
            )));
        }
        if uri.owner == self.app {
            return grant(&self.app, &uri.owner, &uri.name, uri.kind, Some(&self.resources.bundle))
                .map_err(mlua::Error::runtime);
        }
        self.resources.host.resolve(&self.app, uri).await.map_err(super::modules::port_error)
    }
}

pub(crate) async fn require(lua: &Lua, ctx: Arc<AppContext>, name: &str) -> mlua::Result<LuaValue> {
    let uri = Uri::parse(name).map_err(mlua::Error::runtime)?;
    let resolved = ctx.resolve_resource(&uri).await?;
    if uri.kind != Kind::Ipc {
        return resource_handle(lua, ctx, resolved);
    }
    let function = async_function(lua, Role::Vm, move |lua, args: MultiValue| {
        let (ctx, uri) = (ctx.clone(), uri.clone());
        async move {
            if uri.owner == ctx.app {
                let export = ctx.handlers.lock().exports.get(&uri.name).cloned().ok_or_else(|| {
                    mlua::Error::runtime(format!("{uri} is unavailable during app initialization"))
                })?;
                return export.call_async(args).await;
            }
            let args = encode(&lua, args)?;
            let result = idle(ctx.resources.host.clone().invoke(&ctx.app, &uri, args))
                .await?
                .map_err(super::modules::port_error)?;
            decode(&lua, result)
        }
    })?;
    Ok(LuaValue::Function(function))
}

/// Copy only JSON values between isolated VM states. Preserve the number of arguments and return values.
pub(crate) fn encode(lua: &Lua, values: MultiValue) -> mlua::Result<Vec<Value>> {
    values
        .into_iter()
        .map(|value| {
            if let LuaValue::UserData(data) = &value {
                if let Ok(object) = data.borrow::<Object>() {
                    return Ok(object.value());
                }
                if let Ok(array) = data.borrow::<Array>() {
                    return Ok(array.value());
                }
            }
            lua.from_value(value)
        })
        .collect()
}

pub(crate) fn decode(lua: &Lua, values: Vec<Value>) -> mlua::Result<MultiValue> {
    values.into_iter().map(|value| Node::root(value).into_lua_ret(lua, "ipc")).collect()
}
