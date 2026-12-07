//! `neocloud:http`: the request handle, `http.response` and the handler registration.

use super::{context, json_handle};
use crate::HttpRequest;
use mlua_ir::Object;
use neoc_vm::mlua;
use neoc_vm_lib_json::json::{Input, Node};
use neocloud_domain::percent::decode_form;
use serde_json::Value;
use std::sync::Arc;

mlua_ir::unknown_reason!(
    /// Why a handler's result has no declared shape.
    HandlerResult =
        "a string (text), a @neoc/json handle (sent as JSON), an http.response(...), or nil (204)"
);

/// One HTTP request to the app: a handle, read by field and method. The body is read only when asked for.
#[derive(Clone, Debug, Object)]
#[shape(module = "neocloud:http")]
pub struct Request {
    inner: Arc<HttpRequest>,
    /// The server node handling the request.
    node: String,
}

impl Request {
    pub fn new(request: HttpRequest, node: String) -> Self {
        Self { inner: Arc::new(request), node }
    }
}

#[mlua_ir::object(module = "neocloud:http")]
impl Request {
    /// The method, upper case (`GET`, `POST`, …).
    #[get]
    pub fn method(&self) -> String {
        self.inner.method.clone()
    }

    /// The path within the app, starting with `/`.
    #[get]
    pub fn path(&self) -> String {
        self.inner.path.clone()
    }

    /// The query string without the `?`, or `""`.
    #[get]
    pub fn query(&self) -> String {
        self.inner.query.clone()
    }

    /// The node serving the request.
    #[get]
    pub fn node(&self) -> String {
        self.node.clone()
    }

    /// A header's value (case-insensitive name), or `nil`.
    pub fn header(&self, name: String) -> Option<String> {
        self.inner
            .headers
            .get_all(name.as_str())
            .iter()
            .find_map(|value| value.to_str().ok())
            .map(str::to_owned)
    }

    /// One query parameter's value, decoded (`+` and `%XX`), or `nil`.
    pub fn param(&self, name: String) -> Option<String> {
        self.inner.query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode_form(key) == name).then(|| decode_form(value))
        })
    }

    /// The body as text (lossy UTF-8).
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.inner.body).into_owned()
    }

    /// The body parsed as JSON: a `@neoc/json` handle for an object or array, a scalar, or `nil`. Raises for a body
    /// that is not JSON.
    pub fn json(&self) -> mlua::Result<Option<Node>> {
        let value: Value = serde_json::from_slice(&self.inner.body)
            .map_err(|e| mlua::Error::runtime(format!("the body is not JSON: {e}")))?;
        Ok(json_handle(value))
    }

    /// The body's length in bytes.
    pub fn length(&self) -> u32 {
        u32::try_from(self.inner.body.len()).unwrap_or(u32::MAX)
    }
}

/// A response with a status and headers, made by `http.response`.
#[derive(Clone, Debug, Object)]
#[shape(module = "neocloud:http")]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[mlua_ir::object(module = "neocloud:http")]
impl Response {
    /// The status code.
    #[get]
    pub fn status(&self) -> u16 {
        self.status
    }
}

/// A response body: text, or a `@neoc/json` handle or plain data (sent as JSON).
#[derive(mlua_ir::OneOf)]
pub enum Body {
    /// Text, sent as it is.
    Text(String),
    /// JSON: a handle or plain data.
    Json(Input),
}

/// Adds `content-type: <value>` unless the script already set one.
fn default_content_type(headers: &mut Vec<(String, String)>, value: &str) {
    if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("content-type")) {
        headers.push(("content-type".into(), value.into()));
    }
}

#[mlua_ir::module("neocloud:http")]
pub mod api {
    use super::{Body, HandlerResult, Request, Response, context, default_content_type};
    use mlua_ir::{Callback, Unknown};
    use neoc_vm::mlua::{self, Lua};
    use std::collections::BTreeMap;

    /// Serve the app's HTTP requests: `fn(req)` returns a string (text/plain), a `@neoc/json` handle (JSON), an
    /// `http.response(...)`, or `nil` (204). One handler per app; registering again replaces it.
    pub fn on_request(
        lua: &Lua,
        handler: Callback<fn(req: Request) -> Unknown<HandlerResult>>,
    ) -> mlua::Result<()> {
        context(lua)?.handlers.lock().request = Some(handler.into_function().into());
        Ok(())
    }

    /// A response with a status, a body (text, or a handle or plain data sent as JSON) and headers.
    pub fn response(
        status: u16,
        body: Option<Body>,
        headers: Option<BTreeMap<String, String>>,
    ) -> mlua::Result<Response> {
        let mut headers: Vec<(String, String)> = headers.unwrap_or_default().into_iter().collect();
        let body = match body {
            None => Vec::new(),
            Some(Body::Text(text)) => {
                default_content_type(&mut headers, "text/plain; charset=utf-8");
                text.into_bytes()
            }
            Some(Body::Json(input)) => {
                default_content_type(&mut headers, "application/json");
                input.to_json_bytes().map_err(mlua::Error::external)?
            }
        };
        Ok(Response { status, headers, body })
    }
}
