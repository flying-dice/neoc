//! `@lute/net/client`, as Lute's `client.cpp` and `client_websocket.cpp` build it (curl there, `neoc-net` here): a
//! read-only table of `request` and `websocket`.
//!
//! - `request(url, metadata?)` waits for the whole response and returns `{ body, headers, status, ok }`. As curl does
//!   for Lute: a URL without a scheme is `http://`, redirects are followed (up to curl's 30), `Accept: */*` is sent
//!   unless the script sends its own, and a body is sent as curl's `CURLOPT_POSTFIELDS` sends it (a `GET` with a body
//!   is a `POST`, `Content-Type: application/x-www-form-urlencoded` unless the script says otherwise). There are no
//!   time limits but curl's 300 s to connect. A failure is raised as `network request failed: <why>`.
//! - `websocket(url, options?)` waits until the connection is open, then returns its handle (`send`, `close`) and
//!   calls `onopen` on a thread of its own; each message (a string for text, a buffer for binary) goes to
//!   `onmessage`, the end to `onclose(code, reason)` and a failure to `onerror(message)` then `onclose(1006, "")`.
//!   `close` sends an empty close frame and calls `onclose(1000, "")` at once, as Lute does. The connection keeps the
//!   run alive, even once the script has let go of its handle, until it closes.
//!
//! Known differences from Lute: response header names are lower case (curl keeps the server's case) and are those of
//! the last response of a redirect chain (curl's `curl_easy_nextheader(…, 0, …)` gives the first's), several
//! `set-cookie` headers are joined with a line feed where curl joins every header with `", "`, and the reason of a
//! failure is `neoc-net`'s wording, not curl's. TLS is rustls checked against the platform's trust store, as curl's
//! `CURLSSLOPT_NATIVE_CA` checks it.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures_util::{SinkExt as _, StreamExt as _};
use neoc_net::websocket::{self, Socket};
use neoc_net::{ClientOptions, NetError, Prepared, RequestBody, Spawner};
use neoc_vm_core::Life;
use neoc_vm_core::lute::{LuteError, LuteResult, async_function, function};
use neoc_vm_core::mlua::{
    self, AnyUserData, Function, IntoLua, Lua, MultiValue, Table, UserData, UserDataFields, Value,
};
use neoc_vm_core::scheduler::{self, Callbacks, Hold};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

use crate::{Payload, Received, check_string, fail, string_of, type_error};

/// curl's default `CURLOPT_CONNECTTIMEOUT`: 300 s.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(300);
/// curl's default `CURLOPT_MAXREDIRS` (since curl 8.3).
const MAX_REDIRECTS: u32 = 30;
/// curl has no limit on a quiet connection; `neoc-net` needs one, so it is a year.
const IDLE_TIMEOUT: f64 = 365.0 * 24.0 * 3600.0;

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let client = lua.create_table()?;
    client.raw_set("request", async_function(lua, request)?)?;
    client.raw_set("websocket", async_function(lua, connect)?)?;
    client.set_readonly(true);
    Ok(client)
}

/// The spawner of the engine's [`Life`]: shutting the script down closes its connections.
fn spawner(lua: &Lua) -> Spawner {
    let life = Life::of(lua);
    Arc::new(move |future| life.spawn(future).abort_handle())
}

/// `headers = { [string]: string }` of a metadata or options table, as Lute's loop reads them: the entries whose key
/// and value are strings (or numbers).
fn headers_of(lua: &Lua, options: &Table) -> LuteResult<Vec<(String, String)>> {
    let Value::Table(headers) = options.get::<Value>("headers")? else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for pair in headers.pairs::<Value, Value>() {
        let (name, value) = pair?;
        if let (Some(name), Some(value)) = (string_of(lua, &name)?, string_of(lua, &value)?) {
            found.push((
                String::from_utf8_lossy(&name).into_owned(),
                String::from_utf8_lossy(&value).into_owned(),
            ));
        }
    }
    Ok(found)
}

/// A string field of a table, as `lua_isstring` then `lua_tostring` read it.
fn string_field(lua: &Lua, table: &Table, name: &str) -> LuteResult<Option<Vec<u8>>> {
    string_of(lua, &table.get::<Value>(name)?)
}

/// A URL as curl takes it: one without a scheme is `http://`, curl's guess for a plain host.
fn with_scheme(url: &str) -> String {
    if url.contains("://") { url.to_owned() } else { format!("http://{url}") }
}

/// What `request` returns, as Lute builds its table.
struct Response {
    body: Vec<u8>,
    headers: Vec<(String, String)>,
    status: u16,
}

impl IntoLua for Response {
    fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
        let table = lua.create_table_with_capacity(0, 4)?;
        table.raw_set("body", lua.create_string(&self.body)?)?;
        let headers = lua.create_table_with_capacity(0, self.headers.len())?;
        for (name, value) in self.headers {
            headers.raw_set(name, value)?;
        }
        table.raw_set("headers", headers)?;
        table.raw_set("status", i64::from(self.status))?;
        table.raw_set("ok", (200..300).contains(&self.status))?;
        Ok(Value::Table(table))
    }
}

/// `request(url, metadata?)`: the response, once all of it has arrived.
fn request(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<Response>> + use<>> {
    let url = check_string(lua, args.front(), 1, "request")?;
    let url = with_scheme(&String::from_utf8_lossy(&url));
    let mut method = "GET".to_owned();
    let mut body = Vec::new();
    let mut headers = Vec::new();
    if let Some(Value::Table(metadata)) = args.get(1) {
        if let Some(given) = string_field(lua, metadata, "method")? {
            method = String::from_utf8_lossy(&given).into_owned();
        }
        if let Some(given) = string_field(lua, metadata, "body")? {
            body = given;
        }
        headers = headers_of(lua, metadata)?;
    }
    let has = |name: &str| headers.iter().any(|(given, _)| given.eq_ignore_ascii_case(name));
    let mut sent: BTreeMap<String, String> = BTreeMap::new();
    if !has("accept") {
        sent.insert("Accept".to_owned(), "*/*".to_owned());
    }
    let body = if body.is_empty() {
        RequestBody::Empty
    } else {
        // `CURLOPT_POSTFIELDS`: a POST unless the method is set to something else, with curl's form content type
        if method == "GET" {
            "POST".clone_into(&mut method);
        }
        if !has("content-type") {
            sent.insert("Content-Type".to_owned(), "application/x-www-form-urlencoded".to_owned());
        }
        RequestBody::Full(body.into())
    };
    sent.extend(headers);
    let options = ClientOptions {
        headers: sent,
        ca_pem: None,
        connect_timeout: CONNECT_TIMEOUT.as_secs_f64(),
        idle_timeout: IDLE_TIMEOUT,
        timeout: None,
        follow_redirects: true,
        max_redirects: MAX_REDIRECTS,
        max_body: u64::MAX,
    };
    let spawn = spawner(lua);
    Ok(async move {
        let failed = |error: NetError| LuteError::Plain(format!("network request failed: {error}"));
        let prepared = Prepared::new(&method, url, body, &options).map_err(failed)?;
        let response = neoc_net::send(prepared, &spawn).await.map_err(failed)?;
        let status = response.status;
        let headers = response.headers;
        let body = response.body.read_all(u64::MAX).await.map_err(failed)?;
        Ok(Response { body, headers, status })
    })
}

// ---- WebSockets ----

/// Which callbacks a connection was given: an event with none is not scheduled, as Lute's `scheduleCallback` skips a
/// missing one.
#[derive(Clone, Copy, Default)]
struct Handlers {
    open: bool,
    message: bool,
    error: bool,
}

/// Runs a connection's callbacks, each event on a thread of its own: `(event, ...)`. The close event comes even when
/// there is no `onclose`, because it is what lets the connection's hold go.
const DISPATCH: &str = r#"
local onopen, onmessage, onclose, onerror = ...
return function(event, a, b)
    if event == "message" then
        onmessage(a)
    elseif event == "open" then
        onopen()
    elseif event == "error" then
        onerror(a)
    elseif onclose then
        onclose(a, b)
    end
end
"#;

/// What a connection's handle and its task share.
struct Connection {
    callbacks: Callbacks,
    /// Keeps the run alive while the connection is open; let go, on the VM's thread, by the close event.
    hold: Mutex<Option<Hold>>,
    handlers: Handlers,
    /// The connection is closed (by the script, the peer or a failure): `send` is refused.
    closed: AtomicBool,
    /// The close event is scheduled: it comes once.
    close_scheduled: AtomicBool,
}

impl Connection {
    fn event(&self, args: impl FnOnce(&Lua) -> mlua::Result<MultiValue> + Send + 'static) {
        self.callbacks.call(args);
    }

    fn opened(&self) {
        if self.handlers.open {
            self.event(|lua| Ok(MultiValue::from_iter([Value::String(lua.create_string("open")?)])));
        }
    }

    fn message(&self, received: Received) {
        if self.handlers.message {
            self.event(move |lua| {
                Ok(MultiValue::from_iter([
                    Value::String(lua.create_string("message")?),
                    received.into_lua(lua)?,
                ]))
            });
        }
    }

    /// Schedule `onclose(code, reason)`, once; when it runs, the connection lets the run go.
    fn finish(self: &Arc<Self>, code: u16, reason: Vec<u8>) {
        if self.close_scheduled.swap(true, Ordering::SeqCst) {
            return;
        }
        let this = self.clone();
        self.event(move |lua| {
            this.release();
            Ok(MultiValue::from_iter([
                Value::String(lua.create_string("close")?),
                Value::Integer(i64::from(code)),
                Value::String(lua.create_string(reason)?),
            ]))
        });
    }

    /// A failure, as Lute's `closeWithError` reports one: `onerror(message)`, then `onclose(1006, "")`. Nothing when
    /// the connection was closed already.
    fn failed(self: &Arc<Self>, message: String) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        if self.handlers.error {
            self.event(move |lua| {
                Ok(MultiValue::from_iter([
                    Value::String(lua.create_string("error")?),
                    Value::String(lua.create_string(message)?),
                ]))
            });
        }
        self.finish(1006, Vec::new());
    }

    /// Let the run go (on the VM's thread: the hold drops the callback it keeps).
    fn release(&self) {
        let hold = self.hold.lock().unwrap_or_else(PoisonError::into_inner).take();
        drop(hold);
    }
}

/// What the handle asks of the connection's task.
enum Command {
    Send(Message),
    Close,
}

/// A connection's handle, as Lute's `WebSocketHandle` userdata: `send` and `close`.
struct Handle {
    commands: mpsc::UnboundedSender<Command>,
    connection: Arc<Connection>,
}

impl UserData for Handle {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field("__type", "WebSocketHandle");
        fields.add_meta_field_with("__index", |lua| {
            let index = lua.create_table()?;
            index.raw_set("send", function(lua, send)?)?;
            index.raw_set("close", function(lua, close)?)?;
            Ok(index)
        });
    }
}

/// The handle a method was called on (`luaL_checktype(L, 1, LUA_TUSERDATA)`), when it is one.
fn handle_of(value: Option<&Value>, method: &str) -> LuteResult<Option<AnyUserData>> {
    match value {
        Some(Value::UserData(data)) => Ok(data.is::<Handle>().then(|| data.clone())),
        Some(Value::LightUserData(_)) => Ok(None),
        other => type_error(1, method, "userdata", other),
    }
}

/// `ws:send(data)`: a string is sent as text, a buffer as binary. Refused on a closed connection.
fn send(lua: &Lua, args: MultiValue) -> LuteResult<()> {
    const METHOD: &str = "WebSocketHandle.send";
    if args.len() != 2 {
        return fail("websocket send expects exactly 1 payload argument");
    }
    let Some(data) = handle_of(args.front(), METHOD)? else {
        return fail("Invalid or closed websocket");
    };
    let handle = data.borrow::<Handle>()?;
    if handle.connection.closed.load(Ordering::SeqCst) {
        return fail("Invalid or closed websocket");
    }
    let payload = Payload::of(lua, args.get(1), 2, METHOD)?;
    let _ = handle.commands.send(Command::Send(payload.into_message()));
    Ok(())
}

/// `ws:close()`: `onclose(1000, "")` is scheduled at once, then an empty close frame is sent and the connection
/// ends, as Lute's `closeWithCode` does.
fn close(_: &Lua, args: MultiValue) -> LuteResult<()> {
    let Some(data) = handle_of(args.front(), "WebSocketHandle.close")? else {
        return fail("Invalid websocket");
    };
    let handle = data.borrow::<Handle>()?;
    handle.connection.finish(1000, Vec::new());
    if !handle.connection.closed.swap(true, Ordering::SeqCst) {
        let _ = handle.commands.send(Command::Close);
    }
    Ok(())
}

/// A callback of the options table: a function, or none.
fn callback(options: Option<&Table>, name: &str) -> mlua::Result<Option<Function>> {
    match options.map(|options| options.get::<Value>(name)).transpose()? {
        Some(Value::Function(callback)) => Ok(Some(callback)),
        _ => Ok(None),
    }
}

/// `websocket(url, options?)`: the handle, once the connection is open; `onopen` runs after.
fn connect(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<Handle>> + use<>> {
    let url = String::from_utf8_lossy(&check_string(lua, args.front(), 1, "websocket")?).into_owned();
    let options = match args.get(1) {
        Some(Value::Table(options)) => Some(options.clone()),
        _ => None,
    };
    let headers = options.as_ref().map(|options| headers_of(lua, options)).transpose()?.unwrap_or_default();
    let (onopen, onmessage, onclose, onerror) = (
        callback(options.as_ref(), "onopen")?,
        callback(options.as_ref(), "onmessage")?,
        callback(options.as_ref(), "onclose")?,
        callback(options.as_ref(), "onerror")?,
    );
    let handlers =
        Handlers { open: onopen.is_some(), message: onmessage.is_some(), error: onerror.is_some() };
    let dispatch: Function =
        lua.load(DISPATCH).set_name("=websocket").call((onopen, onmessage, onclose, onerror))?;
    let (hold, callbacks) = scheduler::hold(lua, dispatch)?;
    let connection = Arc::new(Connection {
        callbacks,
        hold: Mutex::new(Some(hold)),
        handlers,
        closed: AtomicBool::new(false),
        close_scheduled: AtomicBool::new(false),
    });
    let options = websocket::Options {
        headers: headers.into_iter().collect(),
        connect_timeout: CONNECT_TIMEOUT,
        ..websocket::Options::default()
    };
    let life = Life::of(lua);
    Ok(async move {
        let connected = match websocket::connect(&url, &options).await {
            Ok(connected) => connected,
            Err(error) => {
                connection.release();
                return Err(LuteError::Plain(format!("websocket connect failed: {error}")));
            }
        };
        let (commands, receiver) = mpsc::unbounded_channel();
        life.spawn(run(connected.socket, receiver, connection.clone()));
        connection.opened();
        Ok(Handle { commands, connection })
    })
}

/// A connection's task: what the handle sends goes out, what the peer sends comes in as events.
async fn run(
    mut socket: Socket,
    mut commands: mpsc::UnboundedReceiver<Command>,
    connection: Arc<Connection>,
) {
    // the handle may be collected while the connection is open: its commands end, the connection goes on
    let mut listening = true;
    loop {
        tokio::select! {
            command = commands.recv(), if listening => match command {
                Some(Command::Send(message)) => {
                    if let Err(error) = socket.send(message).await {
                        connection.failed(format!("websocket send failed: {error}"));
                        return;
                    }
                }
                Some(Command::Close) => {
                    let _ = socket.send(Message::Close(None)).await;
                    return;
                }
                None => listening = false,
            },
            incoming = socket.next() => match incoming {
                Some(Ok(Message::Text(text))) => connection.message(Received::Text(text.as_bytes().to_vec())),
                Some(Ok(Message::Binary(bytes))) => connection.message(Received::Binary(bytes.to_vec())),
                Some(Ok(Message::Close(frame))) => {
                    // Lute's `parseClosePayload`: no code is 1000
                    let (code, reason) =
                        frame.map_or((1000, Vec::new()), |frame| (frame.code.into(), frame.reason.as_bytes().to_vec()));
                    if !connection.closed.swap(true, Ordering::SeqCst) {
                        connection.finish(code, reason);
                    }
                    let _ = socket.close(None).await;
                    return;
                }
                Some(Ok(_)) => {}
                Some(Err(error)) => {
                    connection.failed(error.to_string());
                    return;
                }
                None => {
                    connection.failed("the connection was closed".to_owned());
                    return;
                }
            },
        }
    }
}
