//! A bound resource as a handle holds it, shared by the kv, sql and queue handles.

use super::context;
use crate::Platform;
use neoc_vm::mlua::{self, Lua};
use std::sync::Arc;

/// A bound resource as a handle holds it: where it lives, and the platform to reach it through.
pub struct Bound {
    pub resolved: neocloud_domain::bindings::Resolved,
    pub binding: String,
    pub platform: Arc<Platform>,
}

impl std::fmt::Debug for Bound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bound").field("binding", &self.binding).field("resolved", &self.resolved).finish_non_exhaustive()
    }
}

impl Bound {
    pub fn open(lua: &Lua, binding: String, kind: neocloud_domain::bundle::Kind) -> mlua::Result<Arc<Self>> {
        let ctx = context(lua)?;
        let resolved = ctx.binding(&binding, kind)?;
        Ok(Arc::new(Self { resolved, binding, platform: Arc::clone(&ctx.platform) }))
    }

    /// Refuses a write through a binding the owner shares for reading only.
    pub fn writable(&self) -> mlua::Result<()> {
        if self.resolved.read_only {
            return Err(mlua::Error::runtime(format!(
                "binding {} is read-only: {} shares its {} {} for reading",
                self.binding,
                self.resolved.owner,
                self.resolved.kind.word(),
                self.resolved.name
            )));
        }
        Ok(())
    }
}
