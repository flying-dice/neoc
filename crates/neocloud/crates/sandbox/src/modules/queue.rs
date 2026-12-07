//! Owners send and consume queue messages. Queue URI imports provide a producer.

use super::{Platform, bound::Bound, context, json_handle, port_error};
use mlua_ir::{Object, Options};
use neoc_vm::mlua;
use neoc_vm_lib_json::json::{Input, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

/// How `queue.send` sends.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Options)]
#[serde(default, deny_unknown_fields)]
pub struct SendOptions {
    /// Seconds before the message may be delivered (0 to a day: more is refused).
    pub delay: Option<f64>,
}

/// A delivered message: a handle. Return from the handler to acknowledge it; raise to retry it.
#[derive(Clone, Debug, Object)]
#[shape(module = "neocloud:queue")]
pub struct Message {
    pub id: i64,
    pub queue: String,
    pub attempts: i32,
    pub body: Arc<Value>,
}

#[mlua_ir::object(module = "neocloud:queue")]
impl Message {
    /// The message's id.
    #[get]
    pub fn id(&self) -> i64 {
        self.id
    }

    /// The queue it came from.
    #[get]
    pub fn queue(&self) -> String {
        self.queue.clone()
    }

    /// Deliveries so far, this one included.
    #[get]
    pub fn attempts(&self) -> i32 {
        self.attempts
    }

    /// The body: a scalar or a `@neoc/json` handle.
    pub fn body(&self) -> Option<Node> {
        json_handle((*self.body).clone())
    }
}

/// Send `body` to the queue `name` of the app `owner`; returns the message id.
async fn send(
    platform: &Platform,
    owner: &str,
    name: &str,
    body: Input,
    options: Option<SendOptions>,
) -> mlua::Result<i64> {
    let delay = options.and_then(|o| o.delay).unwrap_or(0.0);
    if !(0.0..=86_400.0).contains(&delay) {
        return Err(mlua::Error::runtime("a delay is between 0 and 86400 seconds (one day)"));
    }
    platform.queue.send(owner, name, body.into_value(), delay).await.map_err(port_error)
}

/// A queue producer. The app that owns the queue consumes its messages.
#[derive(Clone, Debug, Object)]
#[shape(module = "neocloud:queue")]
pub struct QueueProducer {
    pub(super) inner: Arc<Bound>,
}

#[mlua_ir::object(module = "neocloud:queue")]
impl QueueProducer {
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

    /// Send `body` (a handle or plain data); returns the message id.
    pub async fn send(&self, body: Input, options: Option<SendOptions>) -> mlua::Result<i64> {
        let b = &self.inner;
        let resolved = b.access(true).await?;
        send(b.platform(), &resolved.uri.owner, &resolved.uri.name, body, options).await
    }
}

#[mlua_ir::module("neocloud:queue")]
pub mod api {
    use super::{Bound, Input, Message, QueueProducer, SendOptions, context};
    use mlua_ir::Callback;
    use neoc_vm::mlua::{self, Lua};

    /// Send `body` (a handle or plain data) to one of the app's queues; returns the message id.
    #[host("Wait")]
    pub async fn send(
        lua: Lua,
        name: String,
        body: Input,
        options: Option<SendOptions>,
    ) -> mlua::Result<i64> {
        if !neocloud_domain::bundle::valid_name(&name) {
            return Err(mlua::Error::runtime(format!("queue `{name}`: use letters, digits, - and _")));
        }
        let ctx = context(&lua)?;
        super::send(&ctx.platform, &ctx.app, &name, body, options).await
    }

    /// Historical: a queue to send to through a named binding of a revision deployed before resource URIs. New deploys
    /// refuse `bindings`: declare the URI in `resource_allowlist` and `require("queue://<app>/<name>")` instead.
    pub fn bind(lua: &Lua, name: String) -> mlua::Result<QueueProducer> {
        Ok(QueueProducer { inner: Bound::open(lua, name, neocloud_domain::bundle::Kind::Queue)? })
    }

    /// Consume a queue: `fn(message)` returns to acknowledge, or raises to retry with backoff (dead-lettered after
    /// the queue's `max_retries`).
    pub fn on_message(lua: &Lua, name: String, handler: Callback<fn(message: Message)>) -> mlua::Result<()> {
        context(lua)?.handlers.lock().messages.insert(name, handler.into_function());
        Ok(())
    }
}
