//! A handle for a resolved resource, shared by the KV, SQL and queue interfaces.

use super::{AppContext, context};
use crate::Platform;
use neoc_vm::mlua::{self, Lua};
use neocloud_domain::{bundle::Kind, resource::Resolved};
use std::sync::Arc;

pub struct Bound {
    pub resolved: Resolved,
    pub binding: String,
    ctx: Arc<AppContext>,
}

impl std::fmt::Debug for Bound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bound")
            .field("binding", &self.binding)
            .field("resolved", &self.resolved)
            .finish_non_exhaustive()
    }
}

impl Bound {
    pub fn open(lua: &Lua, binding: String, kind: Kind) -> mlua::Result<Arc<Self>> {
        let ctx = context(lua)?;
        let resolved = ctx.binding(&binding, kind)?;
        Ok(Arc::new(Self { resolved, binding, ctx }))
    }

    pub fn resource(ctx: Arc<AppContext>, resolved: Resolved) -> Self {
        Self { binding: resolved.uri.shown(), resolved, ctx }
    }

    pub fn platform(&self) -> &Platform {
        &self.ctx.platform
    }

    /// The consumer already authorized the handle when it was opened. Recheck cross-app sharing on every use.
    pub async fn access(&self, write: bool) -> mlua::Result<Resolved> {
        let uri = &self.resolved.uri;
        let resolved = if uri.owner == self.ctx.app {
            self.resolved.clone()
        } else {
            self.ctx
                .resources
                .host
                .resolve(&self.ctx.app, uri)
                .await
                .map_err(|error| self.ctx.shown_error(&error))?
        };
        if write && resolved.read_only {
            return Err(mlua::Error::runtime(format!("{} is read-only", uri.shown())));
        }
        Ok(resolved)
    }
}
