//! The app’s default KV namespace and the interface for KV URI imports.

use super::{Platform, bound::Bound, context, json_handle, port_error};
use mlua_ir::{Object, Options};
use neoc_vm::mlua;
use neoc_vm_lib_json::json::{Array, Input, Node};
use serde::{Deserialize, Serialize};

/// How `kv.put` stores a value.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Options)]
#[serde(default, deny_unknown_fields)]
pub struct PutOptions {
    /// Seconds until the entry expires; it never does when not given.
    pub ttl: Option<f64>,
}

/// Which entries `kv.list` returns.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Options)]
#[serde(default, deny_unknown_fields)]
pub struct ListOptions {
    /// Only keys starting with this.
    pub prefix: Option<String>,
    /// At most this many (default 100, most 1000).
    pub limit: Option<i64>,
}

// The four calls, in a given scope: the app's own (`ctx.app`) or a binding's.

async fn get(platform: &Platform, scope: &str, key: &str) -> mlua::Result<Option<Node>> {
    Ok(platform.kv.get(scope, key).await.map_err(port_error)?.and_then(json_handle))
}

async fn put(
    platform: &Platform,
    scope: &str,
    key: &str,
    value: Input,
    options: Option<PutOptions>,
) -> mlua::Result<()> {
    platform.kv.put(scope, key, value.into_value(), options.and_then(|o| o.ttl)).await.map_err(port_error)
}

async fn delete(platform: &Platform, scope: &str, key: &str) -> mlua::Result<bool> {
    platform.kv.delete(scope, key).await.map_err(port_error)
}

async fn list(platform: &Platform, scope: &str, options: Option<ListOptions>) -> mlua::Result<Array> {
    let options = options.unwrap_or_default();
    let entries = platform
        .kv
        .list(
            scope,
            options.prefix.as_deref().unwrap_or_default(),
            options.limit.unwrap_or(100).clamp(1, 1000),
        )
        .await
        .map_err(port_error)?;
    Ok(Array::from_items(entries.into_iter().filter_map(|e| serde_json::to_value(e).ok()).collect()))
}

/// A KV namespace opened by its resource URI.
#[derive(Clone, Debug, Object)]
#[shape(module = "neocloud:kv")]
pub struct KvNamespace {
    pub(super) inner: std::sync::Arc<Bound>,
}

#[mlua_ir::object(module = "neocloud:kv")]
impl KvNamespace {
    /// The resource address.
    #[get]
    pub fn uri(&self) -> String {
        self.inner.resolved.uri.to_string()
    }

    /// The historical binding name, or the URI for an import.
    #[get]
    pub fn binding(&self) -> String {
        self.inner.binding.clone()
    }

    /// Whether the owner shares it for reading only.
    #[get]
    pub fn read_only(&self) -> bool {
        self.inner.resolved.read_only
    }

    /// The value under `key`: a scalar, a `@neoc/json` handle for an object or array, or `nil`.
    pub async fn get(&self, key: String) -> mlua::Result<Option<Node>> {
        let scope = self.inner.access(false).await?.scope();
        get(self.inner.platform(), &scope, &key).await
    }

    /// Store `value` under `key`, optionally expiring after `ttl` seconds.
    pub async fn put(&self, key: String, value: Input, options: Option<PutOptions>) -> mlua::Result<()> {
        let scope = self.inner.access(true).await?.scope();
        put(self.inner.platform(), &scope, &key, value, options).await
    }

    /// Remove `key`; `true` if it was there.
    pub async fn delete(&self, key: String) -> mlua::Result<bool> {
        let scope = self.inner.access(true).await?.scope();
        delete(self.inner.platform(), &scope, &key).await
    }

    /// Entries in key order, as one `@neoc/json` array of `{ key, value, expires_in_secs }`.
    pub async fn list(&self, options: Option<ListOptions>) -> mlua::Result<Array> {
        let scope = self.inner.access(false).await?.scope();
        list(self.inner.platform(), &scope, options).await
    }
}

#[mlua_ir::module("neocloud:kv")]
pub mod api {
    use super::{Array, Bound, Input, KvNamespace, ListOptions, Node, PutOptions, context};
    use neoc_vm::mlua::{self, Lua};

    /// Historical: a KV namespace through a named binding of a revision deployed before resource URIs. New deploys
    /// refuse `bindings`: declare the URI in `resource_allowlist` and `require("kv://<app>/<name>")` instead.
    pub fn bind(lua: &Lua, name: String) -> mlua::Result<KvNamespace> {
        Ok(KvNamespace { inner: Bound::open(lua, name, neocloud_domain::bundle::Kind::Kv)? })
    }

    /// The value under `key`: a scalar, a `@neoc/json` handle for an object or array, or `nil`.
    #[host("Wait")]
    pub async fn get(lua: Lua, key: String) -> mlua::Result<Option<Node>> {
        let ctx = context(&lua)?;
        super::get(&ctx.platform, &ctx.app, &key).await
    }

    /// Store `value` (a handle or plain data) under `key`, optionally expiring after `ttl` seconds.
    #[host("Wait")]
    pub async fn put(lua: Lua, key: String, value: Input, options: Option<PutOptions>) -> mlua::Result<()> {
        let ctx = context(&lua)?;
        super::put(&ctx.platform, &ctx.app, &key, value, options).await
    }

    /// Remove `key`; `true` if it was there.
    #[host("Wait")]
    pub async fn delete(lua: Lua, key: String) -> mlua::Result<bool> {
        let ctx = context(&lua)?;
        super::delete(&ctx.platform, &ctx.app, &key).await
    }

    /// Entries in key order, as one `@neoc/json` array of `{ key, value, expires_in_secs }`.
    #[host("Wait")]
    pub async fn list(lua: Lua, options: Option<ListOptions>) -> mlua::Result<Array> {
        let ctx = context(&lua)?;
        super::list(&ctx.platform, &ctx.app, options).await
    }
}
