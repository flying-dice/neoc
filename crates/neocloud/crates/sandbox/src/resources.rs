//! Importing platform resources into an app's Lua state.

use crate::modules::{AppContext, resource_handle};
use mlua_ir::IntoLuaRet as _;
use neoc_vm::{
    lifecycle::{Role, async_function, idle},
    mlua::{self, Lua, LuaSerdeExt as _, MultiValue, Value as LuaValue},
};
use neoc_vm_lib_json::json::{Array, Node, Object};
use neocloud_domain::{
    app,
    bundle::{Bundle, Kind},
    resource::{Resolved, Uri, grant, matches},
};
use serde_json::Value;
use std::{future::Future, pin::Pin, sync::Arc};

pub type ResourceResult<'a, T> = Pin<Box<dyn Future<Output = anyhow::Result<T>> + Send + 'a>>;

/// The runtime resolves other apps' active resources and executes their exports. `consumer` and the URI's owner are
/// qualified names.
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
    /// Another app's failure (to resolve, load or answer) as this app is shown it: its namespace's names bare.
    pub(crate) fn shown_error(&self, error: &anyhow::Error) -> mlua::Error {
        mlua::Error::runtime(app::shown_to(&self.app, &error.to_string()))
    }

    /// Authorize `uri`, as the app wrote it: the allowlist is matched on what it wrote, then the owner is read in the
    /// app's own namespace. The answer's URI is the qualified one.
    pub(crate) async fn resolve_resource(&self, uri: &Uri) -> mlua::Result<Resolved> {
        if !self.resources.bundle.resource_allowlist.iter().any(|pattern| matches(pattern, uri)) {
            return Err(mlua::Error::runtime(format!(
                "{uri} isn't in {app}'s resource_allowlist",
                app = app::bare(&self.app)
            )));
        }
        let meant = uri.within(&self.app);
        if meant.owner == self.app {
            return grant(&self.app, &meant.owner, &meant.name, meant.kind, Some(&self.resources.bundle))
                .map_err(mlua::Error::runtime);
        }
        self.resources.host.resolve(&self.app, &meant).await.map_err(|error| self.shown_error(&error))
    }
}

pub(crate) async fn require(lua: &Lua, ctx: Arc<AppContext>, name: &str) -> mlua::Result<LuaValue> {
    let written = Uri::parse(name).map_err(mlua::Error::runtime)?;
    let resolved = ctx.resolve_resource(&written).await?;
    if written.kind != Kind::Ipc {
        return resource_handle(lua, ctx, resolved);
    }
    let uri = resolved.uri;
    let function = async_function(lua, Role::Vm, move |lua, args: MultiValue| {
        let (ctx, uri, written) = (ctx.clone(), uri.clone(), written.clone());
        async move {
            if uri.owner == ctx.app {
                let export = ctx.handlers.lock().exports.get(&uri.name).cloned().ok_or_else(|| {
                    mlua::Error::runtime(format!("{written} is unavailable during app initialization"))
                })?;
                return export.call_async(args).await;
            }
            let args = encode(&lua, args)?;
            let result = idle(ctx.resources.host.clone().invoke(&ctx.app, &uri, args))
                .await?
                .map_err(|error| ctx.shown_error(&error))?;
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
