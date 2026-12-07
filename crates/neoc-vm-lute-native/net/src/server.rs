//! `@lute/net/server`, as Lute's `server.cpp` builds it (uWebSockets there, hyper and tungstenite on tokio here): a
//! read-only table of `serve`.
//!
//! `serve(handler | config)` listens at once (`hostname` `127.0.0.1` and port 3000 unless the config says otherwise;
//! port 0 picks a free one; `reuseport` shares the port) and returns `{ hostname, port, close, upgrade }`. The server
//! keeps the run alive until `close()`, which stops it and its connections and returns whether it was open.
//!
//! - **A request** runs `handler(request, server)` on a thread of its own: `request` is `{ method, path, body, query,
//!   headers }` (the method in capitals, the path without the query, the query's `key=value` pairs decoded as
//!   uWebSockets decodes them, the first of a key kept, header names in lower case, the last of a name kept) and
//!   `server` is the server with an `upgrade` of the request's own. The handler may wait (`task.wait`). It returns a
//!   string (a `200` of `text/html`) or `{ status, body, headers }`; anything else is a `500`, as is an error
//!   (`Server error: <message>`). A status Lute does not name is sent with the reason `Status`, as uWebSockets does.
//! - **A WebSocket** (with a `websocket` table in the config): a `GET` with `Sec-WebSocket-Key` goes to the handler,
//!   which accepts it with `server:upgrade(request)` (true) and returns nothing; without a handler it is accepted.
//!   That handler runs once, without waiting, as Lute resumes it once inside uWebSockets' upgrade callback: one that
//!   waits or yields is let go of there (and what it waited on with it), and the request is answered `500` with
//!   `upgrade handler cannot yield`, unless it had accepted the upgrade first. `open(ws)`, `message(ws, data)` (a string for text, a buffer for binary) and `close(ws, code, reason)` each run
//!   on a thread of their own, with the same handle every time. `ws:send(data)` sends a string as text, a buffer as
//!   binary, and returns the bytes queued (1 for an empty message, 0 once closed); `ws:close(code?, reason?)` sends
//!   the close frame and calls `close` with that code and reason at once, as uWebSockets does. A message may be up
//!   to 16 MiB.
//!
//! Known differences from Lute: `drain` is never called, because a send is queued without limit and never reports backpressure; a close frame
//! with no code reaches `close` as 1005, and a connection that drops as 1006. The `tls` option is not built: a
//! config with one is refused. A request body is read up to 64 MiB, and a longer one is answered `413 Payload Too
//! Large` without running the handler; uWebSockets reads any length into memory, and Lute has no option for it.

use std::convert::Infallible;
use std::net::{SocketAddr, ToSocketAddrs as _};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use futures_util::{SinkExt as _, StreamExt as _};
use http_body_util::{BodyExt as _, Full};
use hyper::body::Incoming;
use hyper::ext::ReasonPhrase;
use hyper::header::{
    CONNECTION, CONTENT_TYPE, HeaderName, HeaderValue, SEC_WEBSOCKET_ACCEPT, SEC_WEBSOCKET_KEY,
    SEC_WEBSOCKET_PROTOCOL, UPGRADE,
};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, StatusCode};
use hyper_util::rt::TokioIo;
use neoc_vm_core::Life;
use neoc_vm_core::lute::{LuteResult, function};
use neoc_vm_core::mlua::{
    self, AnyUserData, Function, LightUserData, Lua, MultiValue, Table, UserData, UserDataFields, Value,
};
use neoc_vm_core::scheduler::{self, Callbacks, Hold};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::sync::{mpsc, oneshot, watch};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Message, Utf8Bytes};

use crate::{Payload, Received, fail, string_of, type_error};

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let server = lua.create_table()?;
    server.raw_set("serve", function(lua, serve)?)?;
    server.set_readonly(true);
    Ok(server)
}

/// Lute's `kWebSocketMaxPayloadLength`: the largest message a server's WebSocket takes.
const MAX_MESSAGE: usize = 16 * 1024 * 1024;
/// The largest request body a server reads (it is held whole in memory, outside the VM's accounting): 64 MiB, the
/// cap of `neoc-net`'s client. uWebSockets sets none and Lute offers no option; a longer body is answered `413`.
const MAX_BODY: usize = 64 * 1024 * 1024;
/// uSockets' listen backlog.
const BACKLOG: u32 = 512;
/// How long the accept loop waits after an accept that failed.
const ACCEPT_RETRY: Duration = Duration::from_millis(10);
/// How long a WebSocket the script closed waits for the peer's close frame before it is dropped.
const CLOSE_GRACE: Duration = Duration::from_secs(5);
/// The reason uWebSockets gives a status it does not name (`std::to_string(status) + " Status"`).
const UNNAMED: ReasonPhrase = ReasonPhrase::from_static(b"Status");

/// The key of a request's upgrade function in its metatable, as Lute's `kRequestUpgradeKey`: a light userdata no
/// script can make.
static UPGRADE_KEY: u8 = 0;

fn upgrade_key() -> LightUserData {
    LightUserData(std::ptr::addr_of!(UPGRADE_KEY).cast_mut().cast())
}

/// Runs a server's callbacks, each event on a thread of its own: `(event, ...)`. A request's handler runs inside
/// `pcall`, so an error becomes a `500` as in Lute, and may wait (Luau's `pcall` lets a thread yield through it). The
/// handler of an upgrade request (one given its upgrade function, `b`) runs once in a coroutine instead, as Lute
/// resumes it once: if it stops before it ends, the coroutine is closed (which lets go of what it waited on) and
/// `yielded` answers. The WebSocket handles live here, by connection, so every callback of a connection gets the same
/// one.
const DISPATCH: &str = r#"
local handler, open, message, close, server, respond, yielded, key = ...
local setmetatable, pcall = setmetatable, pcall
local create, resume, status, closing = coroutine.create, coroutine.resume, coroutine.status, coroutine.close
local sockets = {}
local function noop()
    return false
end
local function finish(responder, ok, ...)
    respond(responder, ok, (...))
end
return function(event, a, b, c)
    if event == "request" then
        local upgrade = b or noop
        setmetatable(a, { [key] = upgrade })
        local current = setmetatable({ upgrade = upgrade }, { __index = server })
        if b == nil then
            finish(c, pcall(handler, a, current))
            return
        end
        local co = create(handler)
        local ok, value = resume(co, a, current)
        if status(co) == "suspended" then
            closing(co)
            yielded(c)
        else
            respond(c, ok, value)
        end
    elseif event == "message" then
        message(sockets[a], b)
    elseif event == "open" then
        sockets[a] = b
        if open then
            open(b)
        end
    else
        local ws = sockets[a]
        sockets[a] = nil
        if close then
            close(ws, b, c)
        end
    end
end
"#;

/// What a server's tasks share.
struct Server {
    callbacks: Callbacks,
    life: Life,
    /// Becomes true when the script closes the server: every task stops.
    stop: watch::Receiver<bool>,
    handler: bool,
    websocket: bool,
    /// The config has a `message` callback (`open` and `close` events always come: they keep the handles).
    message: bool,
    next_socket: AtomicU64,
}

/// What the script's server table holds: the hold that keeps the run alive, and the switch that stops the tasks.
struct Entry {
    hold: Mutex<Option<Hold>>,
    stop: watch::Sender<bool>,
    /// The listening socket, shared with the accept loop: `close` drops it at once, so the port is free when `close`
    /// returns, as uSockets closes its listen socket inside `close`.
    listener: Listener,
}

/// A listening socket that `close` can take away from the loop that accepts on it.
type Listener = Arc<Mutex<Option<TcpListener>>>;

impl Entry {
    /// `close()`: whether the server was open.
    fn close(&self) -> bool {
        let hold = self.hold.lock().unwrap_or_else(PoisonError::into_inner).take();
        let Some(hold) = hold else {
            return false;
        };
        let listener = self.listener.lock().unwrap_or_else(PoisonError::into_inner).take();
        drop(listener);
        self.stop.send_replace(true);
        drop(hold);
        true
    }
}

/// Resolves once the server is closed.
async fn stopped(mut stop: watch::Receiver<bool>) {
    let _ = stop.wait_for(|stopped| *stopped).await;
}

/// A field of the config that is a function, or none.
fn function_field(table: &Table, name: &str) -> mlua::Result<Option<Function>> {
    Ok(match table.get::<Value>(name)? {
        Value::Function(callback) => Some(callback),
        _ => None,
    })
}

/// The config `serve` reads, as Lute's `serve` reads it.
struct Config {
    hostname: String,
    port: i64,
    reuseport: bool,
    handler: Option<Function>,
    websocket: Option<Table>,
}

fn config(lua: &Lua, args: &MultiValue) -> LuteResult<Config> {
    let mut config = Config {
        hostname: "127.0.0.1".to_owned(),
        port: 3000,
        reuseport: false,
        handler: None,
        websocket: None,
    };
    match args.front() {
        Some(Value::Table(table)) => {
            if let Some(hostname) = string_of(lua, &table.get::<Value>("hostname")?)? {
                config.hostname = String::from_utf8_lossy(&hostname).into_owned();
            }
            if let Some(port) = lua.coerce_number(table.get::<Value>("port")?)? {
                #[allow(clippy::cast_possible_truncation)] // `lua_tointeger` truncates
                let port = port as i64;
                config.port = port;
            }
            if let Value::Boolean(reuseport) = table.get::<Value>("reuseport")? {
                config.reuseport = reuseport;
            }
            if let Value::Table(_) = table.get::<Value>("tls")? {
                return fail("tls is not supported by neoc's @lute/net/server");
            }
            config.handler = function_field(table, "handler")?;
            if let Value::Table(websocket) = table.get::<Value>("websocket")? {
                config.websocket = Some(websocket);
            }
            if config.handler.is_none() && config.websocket.is_none() {
                return fail("config table requires a handler function, websocket config, or both");
            }
        }
        Some(Value::Function(handler)) => config.handler = Some(handler.clone()),
        _ => return fail("serve requires a handler function or config table"),
    }
    Ok(config)
}

/// Listen as uSockets does: `SO_REUSEADDR` always (on Unix), `SO_REUSEPORT` only with `reuseport`.
fn listen(hostname: &str, port: i64, reuseport: bool) -> Option<TcpListener> {
    let port = u16::try_from(port).ok()?;
    let address: SocketAddr = (hostname, port).to_socket_addrs().ok()?.next()?;
    let socket = if address.is_ipv4() { TcpSocket::new_v4() } else { TcpSocket::new_v6() }.ok()?;
    #[cfg(unix)]
    {
        socket.set_reuseaddr(true).ok()?;
        socket.set_reuseport(reuseport).ok()?;
    }
    #[cfg(not(unix))]
    let _ = reuseport;
    socket.bind(address).ok()?;
    socket.listen(BACKLOG).ok()
}

/// `serve(handler | config)`: the running server.
fn serve(lua: &Lua, args: MultiValue) -> LuteResult<Table> {
    let config = config(lua, &args)?;
    if tokio::runtime::Handle::try_current().is_err() {
        // coverage-unit-only: the built neoc runs every script inside the engine's runtime, so a server always has one to listen on; only an embedder (or a test) that runs the engine with none can reach it. Unit test: `server::tests::serving_needs_the_engines_runtime`
        return fail("serve needs the engine's runtime: this engine runs no event loop");
    }
    let Some(listener) = listen(&config.hostname, config.port, config.reuseport) else {
        return fail(format!(
            "failed to listen on port {}, is it already in use? consider the reuseport option",
            config.port
        ));
    };
    let port = listener.local_addr().map_or(0, |address| address.port());

    let (stop_tx, stop) = watch::channel(false);
    let listener: Listener = Arc::new(Mutex::new(Some(listener)));
    let entry = Arc::new(Entry { hold: Mutex::new(None), stop: stop_tx, listener: listener.clone() });
    let instance = lua.create_table_with_capacity(0, 4)?;
    instance.raw_set("hostname", config.hostname.as_str())?;
    instance.raw_set("port", i64::from(port))?;
    let closing = entry.clone();
    instance.raw_set("close", function(lua, move |_, _: MultiValue| Ok(closing.close()))?)?;
    instance.raw_set("upgrade", function(lua, upgrade)?)?;

    let websocket = config.websocket.as_ref();
    let field = |name| websocket.map(|table| function_field(table, name)).transpose().map(Option::flatten);
    let (open, message, close) = (field("open")?, field("message")?, field("close")?);
    let respond = lua.create_function(respond)?;
    let yielded = lua.create_function(yielded)?;
    let has_message = message.is_some();
    // on the engine's own built-ins: what the script did to its globals (`coroutine = {}`) changes nothing here
    let dispatch: Function =
        lua.load(DISPATCH).set_name("=serve").set_environment(neoc_vm_core::engine::built_ins(lua)?).call(
            (config.handler.clone(), open, message, close, instance.clone(), respond, yielded, upgrade_key()),
        )?; // coverage-excluded: DISPATCH is a constant chunk that compiles in every engine, and calling it only builds a closure
    let (hold, callbacks) = scheduler::hold(lua, dispatch)?;
    *entry.hold.lock().unwrap_or_else(PoisonError::into_inner) = Some(hold);

    let life = Life::of(lua);
    let server = Arc::new(Server {
        callbacks,
        life: life.clone(),
        stop,
        handler: config.handler.is_some(),
        websocket: config.websocket.is_some(),
        message: has_message,
        next_socket: AtomicU64::new(1),
    });
    let (stop, task) = (server.stop.clone(), life.clone());
    life.spawn(accept(listener, stop, move |stream| {
        task.spawn(connection(stream, server.clone()));
    }));
    Ok(instance)
}

/// `server:upgrade(request)`: whether the request was upgraded to a WebSocket, through the upgrade function its
/// metatable holds (only a WebSocket request's handler can).
fn upgrade(_: &Lua, args: MultiValue) -> LuteResult<Value> {
    const NAME: &str = "server_upgrade";
    let Some(Value::Table(_)) = args.front() else {
        return type_error(1, NAME, "table", args.front());
    };
    let Some(Value::Table(request)) = args.get(1) else {
        return type_error(2, NAME, "table", args.get(1));
    };
    let Some(metatable) = request.metatable() else {
        return Ok(Value::Boolean(false));
    };
    match metatable.raw_get::<Value>(upgrade_key())? {
        Value::Function(upgrade) => Ok(upgrade.call::<Value>(())?),
        _ => Ok(Value::Boolean(false)),
    }
}

// ---- requests ----

/// Where a WebSocket request stands: the handler may accept it until it has answered.
#[derive(Default)]
struct Upgrade(Mutex<UpgradeState>);

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum UpgradeState {
    #[default]
    Pending,
    Upgraded,
    Answered,
}

impl Upgrade {
    /// `server:upgrade(request)` from the handler: true until the handler has answered.
    fn accept(&self) -> bool {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match *state {
            UpgradeState::Pending | UpgradeState::Upgraded => {
                *state = UpgradeState::Upgraded;
                true
            }
            UpgradeState::Answered => false,
        }
    }

    /// The handler has answered: whether it accepted the upgrade.
    fn answer(&self) -> bool {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let upgraded = *state == UpgradeState::Upgraded;
        *state = UpgradeState::Answered;
        upgraded
    }
}

/// What the handler decided.
enum Answer {
    Upgrade,
    Response(hyper::Response<Full<Bytes>>),
}

/// Where a handler's answer goes.
struct Responder {
    sender: Mutex<Option<oneshot::Sender<Answer>>>,
    upgrade: Option<Arc<Upgrade>>,
}

impl UserData for Responder {}

/// `respond(responder, ok, value)`: the handler returned `value` (or raised it, `ok` false).
fn respond(lua: &Lua, (responder, ok, value): (AnyUserData, bool, Value)) -> mlua::Result<()> {
    let responder = responder.borrow::<Responder>()?;
    let upgraded = responder.upgrade.as_ref().is_some_and(|upgrade| upgrade.answer());
    let answer = if upgraded { Answer::Upgrade } else { Answer::Response(response_of(lua, ok, &value)?) };
    send_answer(&responder, answer);
    Ok(())
}

/// `yielded(responder)`: an upgrade request's handler stopped before it ended. Lute answers `500 upgrade handler
/// cannot yield`, unless the handler had accepted the upgrade before it stopped.
fn yielded(_: &Lua, responder: AnyUserData) -> mlua::Result<()> {
    let responder = responder.borrow::<Responder>()?;
    let upgraded = responder.upgrade.as_ref().is_some_and(|upgrade| upgrade.answer());
    let answer = if upgraded {
        Answer::Upgrade
    } else {
        Answer::Response(plain(StatusCode::INTERNAL_SERVER_ERROR, "upgrade handler cannot yield"))
    };
    send_answer(&responder, answer);
    Ok(())
}

/// Hand the handler's answer to the request's task, once.
fn send_answer(responder: &Responder, answer: Answer) {
    let sender = responder.sender.lock().unwrap_or_else(PoisonError::into_inner).take();
    let _ = sender.map(|sender| sender.send(answer).is_ok());
}

/// A response with a plain body.
fn plain(status: StatusCode, body: impl Into<Bytes>) -> hyper::Response<Full<Bytes>> {
    let mut response = hyper::Response::new(Full::new(body.into()));
    *response.status_mut() = status;
    response
}

/// The response a handler's result is, as Lute's `handleResponse` writes it.
fn response_of(lua: &Lua, ok: bool, value: &Value) -> mlua::Result<hyper::Response<Full<Bytes>>> {
    let text = |value: &Value| -> mlua::Result<Option<Vec<u8>>> {
        string_of(lua, value).map_err(|_| mlua::Error::runtime("the handler's result cannot be read"))
    };
    // `std::string s = lua_tostring(...)`: Lute copies a string result, an error and a header as a C string, which
    // ends at the first NUL (a response table's `body` is copied with its length)
    let c_text = |value: &Value| -> mlua::Result<Option<Vec<u8>>> {
        Ok(text(value)?.map(|mut bytes| {
            if let Some(end) = bytes.iter().position(|byte| *byte == 0) {
                bytes.truncate(end);
            }
            bytes
        }))
    };
    if !ok {
        let message = c_text(value)?.unwrap_or_else(|| b"Server error".to_vec());
        return Ok(plain(
            StatusCode::INTERNAL_SERVER_ERROR,
            [b"Server error: ".as_slice(), &message].concat(),
        ));
    }
    if let Some(body) = c_text(value)? {
        let mut response = plain(StatusCode::OK, body);
        response.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
        return Ok(response);
    }
    let Value::Table(table) = value else {
        return Ok(plain(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Handler must return a string or a response table",
        ));
    };
    #[allow(clippy::cast_possible_truncation)] // `lua_tointeger` truncates
    let status = lua.coerce_number(table.get::<Value>("status")?)?.map_or(200, |status| status as i64);
    let body = match table.get::<Value>("body")? {
        Value::Nil => Vec::new(),
        body => text(&body)?.unwrap_or_default(),
    };
    let mut response = plain(StatusCode::OK, body);
    match u16::try_from(status).ok().and_then(|status| StatusCode::from_u16(status).ok()) {
        Some(code) => {
            *response.status_mut() = code;
            if !matches!(status, 200 | 201 | 204 | 400 | 401 | 403 | 404 | 500) {
                response.extensions_mut().insert(UNNAMED);
            }
        }
        None => *response.status_mut() = StatusCode::INTERNAL_SERVER_ERROR,
    }
    if let Value::Table(headers) = table.get::<Value>("headers")? {
        for pair in headers.pairs::<Value, Value>() {
            let (name, value) = pair?;
            if let (Some(name), Some(value)) = (c_text(&name)?, c_text(&value)?) {
                let _ = header(&name, &value).map(|(name, value)| response.headers_mut().append(name, value));
            }
        }
    }
    Ok(response)
}

/// A header the wire can carry: a name and a value that are valid, or nothing (uWebSockets would write them as they
/// are, but a name with a space in it is no header).
fn header(name: &[u8], value: &[u8]) -> Option<(HeaderName, HeaderValue)> {
    HeaderName::from_bytes(name).ok().zip(HeaderValue::from_bytes(value).ok())
}

/// The value of the query's `key`, as uWebSockets' `getDecodedQueryValue` finds it: the first `key=value` with that
/// key, `+` as a space and `%xx` as its byte; nothing when a `%` has not two characters after it.
fn query_value(query: &[u8], key: &[u8]) -> Vec<u8> {
    // uWebSockets finds nothing for a key with no name, whatever `=value` the query holds for it
    if key.is_empty() {
        return Vec::new();
    }
    let mut values = query.split(|byte| *byte == b'&').filter_map(|statement| {
        let equal = statement.iter().position(|byte| *byte == b'=')?;
        (&statement[..equal] == key).then(|| &statement[equal + 1..])
    });
    values.next().map_or_else(Vec::new, decode)
}

/// A query value as uWebSockets decodes it: it ends at a NUL, `+` is a space, `%xx` is its byte, and a `%` with fewer
/// than two characters after it makes the whole value empty.
fn decode(value: &[u8]) -> Vec<u8> {
    let mut decoded = Vec::with_capacity(value.len());
    let mut i = 0;
    while i < value.len() && value[i] != 0 {
        match value[i] {
            b'%' => {
                if i + 2 >= value.len() {
                    return Vec::new();
                }
                // `unsigned char` arithmetic: a byte that is no hex digit can carry out of the byte
                decoded.push(hex(value[i + 1]).wrapping_mul(16).wrapping_add(hex(value[i + 2])));
                i += 2;
            }
            b'+' => decoded.push(b' '),
            byte => decoded.push(byte),
        }
        i += 1;
    }
    decoded
}

/// uWebSockets' `hexValue`: a hex digit's value, and for a byte that is none the number the same arithmetic gives
/// (read off the pinned Lute for every printable byte, so `%zz` decodes to the byte Lute decodes it to): `c - '0'` up
/// to `'9'`, then `c - 87` where bits 4 and 5 differ (`a`-`f` among them) and `c - 55` elsewhere (`A`-`F` among them).
fn hex(digit: u8) -> u8 {
    if digit <= b'9' {
        digit.wrapping_sub(b'0')
    } else if (digit >> 4 ^ digit >> 5) & 1 == 1 {
        digit.wrapping_sub(b'a' - 10)
    } else {
        digit.wrapping_sub(b'A' - 10)
    }
}

/// The query table Lute's `parseQuery` builds from `query` (without its `?`).
fn query_table(lua: &Lua, query: &[u8]) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    if query.is_empty() {
        return Ok(table);
    }
    for pair in query.split(|byte| *byte == b'&') {
        if let Some(equal) = pair.iter().position(|byte| *byte == b'=') {
            let key = &pair[..equal];
            table.raw_set(lua.create_string(key)?, lua.create_string(query_value(query, key))?)?;
        }
    }
    Ok(table)
}

/// A request as the handler gets it.
struct Request {
    method: String,
    path: Vec<u8>,
    query: Vec<u8>,
    headers: Vec<(Vec<u8>, Vec<u8>)>,
    body: Bytes,
}

impl Request {
    fn into_lua(self, lua: &Lua) -> mlua::Result<Table> {
        let table = lua.create_table_with_capacity(0, 5)?;
        table.raw_set("method", self.method)?;
        table.raw_set("path", lua.create_string(&self.path)?)?;
        table.raw_set("query", query_table(lua, &self.query)?)?;
        let headers = lua.create_table()?;
        for (name, value) in self.headers {
            headers.raw_set(lua.create_string(name)?, lua.create_string(value)?)?;
        }
        table.raw_set("headers", headers)?;
        table.raw_set("body", lua.create_string(&self.body)?)?;
        Ok(table)
    }
}

/// Whether `request` is one uWebSockets' WebSocket route takes: a `GET` with a `Sec-WebSocket-Key`.
fn is_upgrade(request: &hyper::Request<Incoming>) -> bool {
    request.method() == Method::GET
        && request.headers().get(SEC_WEBSOCKET_KEY).is_some_and(|key| !key.as_bytes().is_empty())
}

/// Answer one request.
async fn answer(server: Arc<Server>, mut request: hyper::Request<Incoming>) -> hyper::Response<Full<Bytes>> {
    let upgrading = server.websocket && is_upgrade(&request);
    if !server.handler {
        return if upgrading {
            accept_websocket(&server, request)
        } else {
            plain(StatusCode::NOT_FOUND, "No handler configured")
        };
    }
    // uWebSockets' `getFullUrl`: the request's target as it was sent
    let target = request.uri().to_string().into_bytes();
    let (path, query) = match target.iter().position(|byte| *byte == b'?') {
        Some(at) => (target[..at].to_vec(), target[at + 1..].to_vec()),
        None => (target, Vec::new()),
    };
    let headers = request
        .headers()
        .iter()
        .map(|(name, value)| (name.as_str().as_bytes().to_vec(), value.as_bytes().to_vec()))
        .collect();
    let body = if upgrading {
        Bytes::new()
    } else {
        match read_body(request.body_mut()).await {
            Ok(body) => body,
            Err((status, text)) => return plain(status, text),
        }
    };
    let method = request.method().as_str().to_ascii_uppercase();
    let received = Request { method, path, query, headers, body };
    let upgrade = upgrading.then(|| Arc::new(Upgrade::default()));
    let (sender, answered) = oneshot::channel();
    let responder = Responder { sender: Mutex::new(Some(sender)), upgrade: upgrade.clone() };
    server.callbacks.call(move |lua| {
        let accept = match upgrade {
            Some(upgrade) => {
                Value::Function(lua.create_function(move |_, _: MultiValue| Ok(upgrade.accept()))?)
            }
            None => Value::Nil,
        };
        Ok(MultiValue::from_iter([
            Value::String(lua.create_string("request")?),
            Value::Table(received.into_lua(lua)?),
            accept,
            Value::UserData(lua.create_userdata(responder)?),
        ]))
    });
    match settled(answered.await) {
        Answer::Upgrade => accept_websocket(&server, request),
        Answer::Response(response) => response,
    }
}

/// What a request's task goes on with: the handler's answer, or a `500` when no answer will ever come (the sender was
/// dropped: the server was closed before the handler ran).
fn settled(answer: Result<Answer, oneshot::error::RecvError>) -> Answer {
    answer.unwrap_or_else(|_| no_answer())
}

/// The `500` of a request nothing answered.
#[rustfmt::skip]
fn no_answer() -> Answer { Answer::Response(plain(StatusCode::INTERNAL_SERVER_ERROR, "Server error")) } // coverage-unit-only: the sender is dropped only when the scheduler lets go of the callback thread of a request whose connection still waits, a race with `close` (which cancels the connection first) that no script can bring about at will. Unit test: `server::tests::an_answer_that_never_comes_is_a_500`

/// A request's whole body, or the status and text of the answer that refuses it: `413` past [`MAX_BODY`], `400` when the stream fails.
async fn read_body<B>(body: B) -> Result<Bytes, (StatusCode, &'static str)>
where
    B: hyper::body::Body<Data = Bytes>,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    match http_body_util::Limited::new(body, MAX_BODY).collect().await {
        Ok(collected) => Ok(collected.to_bytes()),
        Err(error) if error.is::<http_body_util::LengthLimitError>() => {
            Err((StatusCode::PAYLOAD_TOO_LARGE, "Payload Too Large"))
        }
        // coverage-unit-only: the body stream fails only when the peer cuts the connection in the middle of it, which neither Lute's client nor neoc's does, and no feature has another peer. Unit test: `server::tests::a_body_stream_that_fails_is_answered_400`
        Err(_) => Err((StatusCode::BAD_REQUEST, "")),
    }
}

/// Accept a WebSocket request: `101 Switching Protocols`, and the connection's task once hyper hands the socket over.
fn accept_websocket(
    server: &Arc<Server>,
    mut request: hyper::Request<Incoming>,
) -> hyper::Response<Full<Bytes>> {
    let key = request.headers().get(SEC_WEBSOCKET_KEY).map(|key| derive_accept_key(key.as_bytes()));
    let Some(accept) = key.and_then(|key| HeaderValue::from_str(&key).ok()) else {
        // coverage-excluded: only a request with a non-empty `Sec-WebSocket-Key` is taken for an upgrade, and the key derived from one is base64, which is always a valid header value
        return plain(StatusCode::BAD_REQUEST, Bytes::new());
    };
    let protocol = request.headers().get(SEC_WEBSOCKET_PROTOCOL).cloned();
    let upgraded = hyper::upgrade::on(&mut request);
    let task = server.clone();
    server.life.spawn(async move {
        let stop = task.stop.clone();
        tokio::select! {
            () = stopped(stop) => {}
            () = async {
                // nothing to serve when the upgrade failed
                futures_util::future::OptionFuture::from(
                    upgraded.await.ok().map(|upgraded| socket(task.clone(), TokioIo::new(upgraded))),
                )
                .await;
            } => {}
        }
    });
    let mut response = plain(StatusCode::SWITCHING_PROTOCOLS, Bytes::new());
    let headers = response.headers_mut();
    headers.insert(UPGRADE, HeaderValue::from_static("websocket"));
    headers.insert(CONNECTION, HeaderValue::from_static("Upgrade"));
    headers.insert(SEC_WEBSOCKET_ACCEPT, accept);
    // uWebSockets answers with the offer as it came, a list included, which is no protocol a client can have chosen
    // (RFC 6455 names one) and which a client that checks the answer, as neoc's does, refuses: the first is answered
    let first = protocol
        .as_ref()
        .and_then(|protocol| protocol.to_str().ok())
        .and_then(|offer| offer.split(',').map(str::trim).find(|name| !name.is_empty()))
        .and_then(|name| HeaderValue::from_str(name).ok());
    if let Some(protocol) = first {
        headers.insert(SEC_WEBSOCKET_PROTOCOL, protocol);
    }
    response
}

/// What the accept loop takes connections from: a listening socket (a test passes one that fails).
trait Acceptor {
    fn poll_accept(&self, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<TcpStream>>;
}

impl Acceptor for TcpListener {
    fn poll_accept(&self, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<TcpStream>> {
        TcpListener::poll_accept(self, cx).map_ok(|(stream, _)| stream)
    }
}

/// Accept connections, handing each to `serve`, until the server is closed: `stop` is set, which `close` does right
/// after it takes the listening socket away.
async fn accept<A: Acceptor>(
    listener: Arc<Mutex<Option<A>>>,
    stop: watch::Receiver<bool>,
    mut serve: impl FnMut(TcpStream),
) {
    loop {
        let next = std::future::poll_fn(|cx| {
            match listener.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
                Some(listener) => listener.poll_accept(cx),
                // closed: `stop` is set next and wakes the select below
                None => std::task::Poll::Pending,
            }
        });
        tokio::select! {
            () = stopped(stop.clone()) => return,
            accepted = next => match accepted {
                Ok(stream) => serve(stream),
                // coverage-unit-only: an accept fails only when the process is out of descriptors or a peer reset before it was accepted, which the built binary meets only under a descriptor limit that no feature sets and that would starve the script's own sockets too. Unit test: `server::tests::an_accept_that_fails_is_tried_again`
                Err(_) => retry_accept().await,
            },
        }
    }
}

/// Out of descriptors, or a connection that went before it was accepted: wait a moment, then try again.
#[rustfmt::skip]
async fn retry_accept() { tokio::time::sleep(ACCEPT_RETRY).await; } // coverage-unit-only: reached only through a failed accept (see `accept`). Unit test: `server::tests::an_accept_that_fails_is_tried_again`

/// Serve one connection's requests until it ends or the server is closed.
async fn connection(stream: TcpStream, server: Arc<Server>) {
    let _ = stream.set_nodelay(true);
    let stop = server.stop.clone();
    let service = service_fn(move |request| {
        let server = server.clone();
        async move { Ok::<_, Infallible>(answer(server, request).await) }
    });
    let serving = http1::Builder::new().serve_connection(TokioIo::new(stream), service).with_upgrades();
    tokio::select! {
        () = stopped(stop) => {}
        _ = serving => {}
    }
}

// ---- WebSockets ----

/// What the handle asks of its connection's task.
enum Out {
    Send(Message),
    Close(u16, Vec<u8>),
}

/// A server WebSocket, as Lute's `ServerWebSocketHandle` userdata: `send` and `close`.
struct ServerSocket {
    id: u64,
    commands: mpsc::UnboundedSender<Out>,
    closed: Arc<AtomicBool>,
    callbacks: Callbacks,
}

impl UserData for ServerSocket {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field("__type", "ServerWebSocketHandle");
        fields.add_meta_field_with("__index", |lua| {
            let index = lua.create_table()?;
            index.raw_set("send", function(lua, socket_send)?)?;
            index.raw_set("close", function(lua, socket_close)?)?;
            Ok(index)
        });
    }
}

/// The close event of connection `id`: `close(ws, code, reason)`.
fn close_event(callbacks: &Callbacks, id: u64, code: u16, reason: Vec<u8>) {
    callbacks.call(move |lua| {
        Ok(MultiValue::from_iter([
            Value::String(lua.create_string("close")?),
            Value::Integer(i64::try_from(id).unwrap_or(i64::MAX)),
            Value::Integer(i64::from(code)),
            Value::String(lua.create_string(reason)?),
        ]))
    });
}

/// The handle a method was called on (`luaL_checktype(L, 1, LUA_TUSERDATA)`), when it is one.
fn socket_of(value: Option<&Value>, method: &str) -> LuteResult<Option<AnyUserData>> {
    match value {
        Some(Value::UserData(data)) => Ok(data.is::<ServerSocket>().then(|| data.clone())),
        other => type_error(1, method, "userdata", other),
    }
}

/// `ws:send(data)`: the bytes queued (1 for an empty message), 0 once the connection is closed.
fn socket_send(lua: &Lua, args: MultiValue) -> LuteResult<i64> {
    const METHOD: &str = "ServerWebSocketHandle.send";
    if args.len() != 2 {
        return fail("websocket send expects exactly 1 payload argument");
    }
    let Some(data) = socket_of(args.front(), METHOD)? else {
        return Ok(0);
    };
    let socket = data.borrow::<ServerSocket>()?;
    if socket.closed.load(Ordering::SeqCst) {
        return Ok(0);
    }
    let payload = Payload::of(lua, args.get(1), 2, METHOD)?;
    Ok(queue(&socket, payload))
}

/// Queue a payload for the connection's task, and answer the bytes queued (1 for an empty one): 0 when the connection
/// closed while the payload was being prepared, or its task is gone.
fn queue(socket: &ServerSocket, payload: Payload) -> i64 {
    let queued = i64::try_from(payload.len().max(1)).unwrap_or(i64::MAX);
    if socket.closed.load(Ordering::SeqCst) {
        // coverage-unit-only: the connection closes on another thread between the check in `socket_send` and this one, an interleaving no script can bring about at will. Unit test: `server::tests::a_payload_prepared_while_the_connection_closed_is_not_queued`
        return 0;
    }
    if socket.commands.send(Out::Send(payload.into_message())).is_err() {
        // coverage-unit-only: the connection's task ends between the check above and this send, an interleaving of two threads that no script can bring about at will. Unit test: `server::tests::a_send_to_a_connection_that_ended_answers_zero`
        return 0;
    }
    queued
}

/// `ws:close(code?, reason?)`: the close frame goes out and `close(ws, code, reason)` is called with them, as
/// uWebSockets' `end` does.
fn socket_close(lua: &Lua, args: MultiValue) -> LuteResult<()> {
    const METHOD: &str = "ServerWebSocketHandle.close";
    let Some(data) = socket_of(args.front(), METHOD)? else {
        return Ok(());
    };
    let socket = data.borrow::<ServerSocket>()?;
    if socket.closed.load(Ordering::SeqCst) {
        return Ok(());
    }
    let code = match args.get(1) {
        None | Some(Value::Nil) => 1000,
        Some(value) => match lua.coerce_integer(value.clone())? {
            Some(code) => code,
            None => return type_error(2, METHOD, "number", Some(value)),
        },
    };
    let Ok(code) = u16::try_from(code) else {
        return fail(format!("invalid websocket close code {code}"));
    };
    let reason = match args.get(2) {
        None | Some(Value::Nil) => Vec::new(),
        Some(value) => match string_of(lua, value)? {
            Some(reason) => reason,
            None => return type_error(3, METHOD, "string", Some(value)),
        },
    };
    // whoever sets the flag first reports the end (the connection's task may be doing the same)
    let _ = (!socket.closed.swap(true, Ordering::SeqCst)).then(|| {
        close_event(&socket.callbacks, socket.id, code, reason.clone());
        let _ = socket.commands.send(Out::Close(code, reason));
    });
    Ok(())
}

/// A WebSocket connection's task: what the handle sends goes out, what the client sends comes in as events.
async fn socket<S: AsyncRead + AsyncWrite + Unpin>(server: Arc<Server>, io: S) {
    let config =
        WebSocketConfig::default().max_message_size(Some(MAX_MESSAGE)).max_frame_size(Some(MAX_MESSAGE));
    let mut ws = WebSocketStream::from_raw_socket(io, Role::Server, Some(config)).await;
    let id = server.next_socket.fetch_add(1, Ordering::Relaxed);
    let (commands, mut receiver) = mpsc::unbounded_channel();
    let closed = Arc::new(AtomicBool::new(false));
    let handle = ServerSocket { id, commands, closed: closed.clone(), callbacks: server.callbacks.clone() };
    server.callbacks.call(move |lua| {
        Ok(MultiValue::from_iter([
            Value::String(lua.create_string("open")?),
            Value::Integer(i64::try_from(id).unwrap_or(i64::MAX)),
            Value::UserData(lua.create_userdata(handle)?),
        ]))
    });
    let message = |received: Received| {
        let _ = server.message.then(|| {
            server.callbacks.call(move |lua| {
                Ok(MultiValue::from_iter([
                    Value::String(lua.create_string("message")?),
                    Value::Integer(i64::try_from(id).unwrap_or(i64::MAX)),
                    received.into_lua(lua)?,
                ]))
            });
        });
    };
    // the end of the connection, told to the script once: by the first of the script's `close`, a close frame and a
    // connection that broke
    let finish = |code: u16, reason: Vec<u8>| {
        let _ =
            (!closed.swap(true, Ordering::SeqCst)).then(|| close_event(&server.callbacks, id, code, reason));
    };
    loop {
        tokio::select! {
            command = receiver.recv() => match command {
                Some(Out::Send(out)) => {
                    if ws.send(out).await.is_err() {
                        // coverage-unit-only: the peer broke the connection while a message was written to it, which neither Lute's server and client nor neoc's do to one another, and no feature has another peer. Unit test: `server::tests::a_send_that_fails_ends_the_connection_and_a_handle_is_checked`
                        return finish(1006, Vec::new());
                    }
                }
                Some(Out::Close(code, reason)) => {
                    let reason = Utf8Bytes::from(String::from_utf8_lossy(&reason).into_owned());
                    let _ = ws.close(Some(CloseFrame { code: code.into(), reason })).await;
                    // the client answers with its close frame; nothing more is said to the script
                    let _ = tokio::time::timeout(CLOSE_GRACE, async { while ws.next().await.is_some() {} }).await;
                    return;
                }
                // coverage-excluded: the handle the script holds keeps the sender alive until the close event takes it away, and the task has ended by then, so the channel never closes under a running task
                None => return,
            },
            incoming = ws.next() => match incoming {
                Some(Ok(Message::Text(text))) => message(Received::Text(text.as_bytes().to_vec())),
                Some(Ok(Message::Binary(bytes))) => message(Received::Binary(bytes.to_vec())),
                Some(Ok(Message::Close(frame))) => {
                    let (code, reason) =
                        frame.map_or((1005, Vec::new()), |frame| (frame.code.into(), frame.reason.as_bytes().to_vec()));
                    finish(code, reason);
                    // tungstenite answers the close frame as it flushes
                    let _ = ws.close(None).await;
                    return;
                }
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return finish(1006, Vec::new()),
            },
        }
    }
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
