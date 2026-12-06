//! `@lute/net`, as Lute's `lute/net/src` builds it: `@lute/net/client` (`request` and `websocket`, curl in Lute),
//! `@lute/net/server` (`serve`, uWebSockets in Lute) and `@lute/net`, a read-only table of the two.
//!
//! Each behaves as Lute's C++ does where that differs from its `.luau` definitions; see [`client`] and [`server`] for
//! the details. What the script is told of an event (a request to a server, a WebSocket that opens, a message, a
//! close) runs its callback on a thread of its own through the [scheduler](neoc_vm_core::scheduler), as Lute's
//! `scheduleLuauCallback` does, and a live server or client WebSocket keeps the run alive, as its libuv handle keeps
//! Lute's loop alive. The network work runs on tokio, outside the VM: a server answers its sockets while the script
//! runs, and waits for the script only for what the script decides (a handler's response).
//!
//! Errors are raised as Lute raises them, as plain strings ([`neoc_vm_core::lute::function`]).

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

pub mod client;
pub mod server;

use neoc_vm_core::lute::{LuteError, LuteResult};
use neoc_vm_core::mlua::{self, Lua, Table, Value};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::frame::Frame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::{Data, OpCode};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "net", open }
}

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "net/client", open: client::open }
}

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "net/server", open: server::open }
}

/// `@lute/net`: `{ client = <@lute/net/client>, server = <@lute/net/server> }`, read-only as Lute's `Net::pushLibrary`
/// leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the tables or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let net = lua.create_table()?;
    net.raw_set("client", client::open(lua)?)?;
    net.raw_set("server", server::open(lua)?)?;
    net.set_readonly(true);
    Ok(net)
}

/// `luaL_error`: the message after the calling line.
pub(crate) fn fail<T>(message: impl Into<String>) -> LuteResult<T> {
    Err(LuteError::Located(message.into()))
}

/// `luaL_typename`: an argument's type as Luau names it, `no value` when there is none.
pub(crate) fn type_name(value: Option<&Value>) -> &'static str {
    match value {
        None => "no value",
        Some(Value::UserData(_) | Value::LightUserData(_)) => "userdata",
        Some(value) => value.type_name(),
    }
}

/// `luaL_typeerrorL(L, index, expected)`, in the function Lute names `function`.
pub(crate) fn type_error<T>(
    index: usize,
    function: &str,
    expected: &str,
    got: Option<&Value>,
) -> LuteResult<T> {
    match got {
        None => fail(format!("missing argument #{index} to '{function}' ({expected} expected)")),
        Some(value) => fail(format!(
            "invalid argument #{index} to '{function}' ({expected} expected, got {})",
            type_name(Some(value))
        )),
    }
}

/// `lua_isstring` and `lua_tolstring`: a string's bytes, or a number's as Luau writes it; nothing for anything else.
pub(crate) fn string_of(lua: &Lua, value: &Value) -> LuteResult<Option<Vec<u8>>> {
    Ok(match value {
        Value::String(text) => Some(text.as_bytes().to_vec()),
        Value::Integer(_) | Value::Number(_) => {
            lua.coerce_string(value.clone())?.map(|text| text.as_bytes().to_vec())
        }
        _ => None,
    })
}

/// `luaL_checkstring(L, index)` (1-based) in the function Lute names `function`.
pub(crate) fn check_string(
    lua: &Lua,
    value: Option<&Value>,
    index: usize,
    function: &str,
) -> LuteResult<Vec<u8>> {
    if let Some(bytes) = value.map(|value| string_of(lua, value)).transpose()?.flatten() {
        return Ok(bytes);
    }
    type_error(index, function, "string", value)
}

/// What a WebSocket sends, as Lute's `extractWebSocketPayload` reads it: a string (or a number, as `lua_isstring`
/// takes one) is a text message, a buffer a binary one.
pub(crate) enum Payload {
    Text(Vec<u8>),
    Binary(Vec<u8>),
}

impl Payload {
    /// The payload argument at `index`, or `luaL_typeerrorL`'s refusal in the function Lute names `function`.
    pub(crate) fn of(lua: &Lua, value: Option<&Value>, index: usize, function: &str) -> LuteResult<Self> {
        if let Some(Value::Buffer(buffer)) = value {
            return Ok(Self::Binary(buffer.to_vec()));
        }
        if let Some(bytes) = value.map(|value| string_of(lua, value)).transpose()?.flatten() {
            return Ok(Self::Text(bytes));
        }
        type_error(index, function, "string or buffer", value)
    }

    /// How many bytes it holds.
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Text(bytes) | Self::Binary(bytes) => bytes.len(),
        }
    }

    /// The message on the wire. Text that is not UTF-8 goes as it is, in a text frame, as curl and uWebSockets send a
    /// script's bytes.
    pub(crate) fn into_message(self) -> Message {
        match self {
            Self::Binary(bytes) => Message::Binary(bytes.into()),
            Self::Text(bytes) => match String::from_utf8(bytes) {
                Ok(text) => Message::Text(text.into()),
                Err(error) => {
                    Message::Frame(Frame::message(error.into_bytes(), OpCode::Data(Data::Text), true))
                }
            },
        }
    }
}

/// A message received, as Lute hands it to a callback: text as a string, binary as a buffer.
pub(crate) enum Received {
    Text(Vec<u8>),
    Binary(Vec<u8>),
}

impl Received {
    /// The message as a Lua value.
    pub(crate) fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
        match self {
            Self::Text(bytes) => Ok(Value::String(lua.create_string(bytes)?)),
            Self::Binary(bytes) => Ok(Value::Buffer(lua.create_buffer(bytes)?)),
        }
    }
}

#[cfg(test)]
mod tests {
    use neoc_vm_core::mlua;
    use neoc_vm_core::scheduler::{Scheduler, defer_current};

    /// An engine with `client`, `server` and `net` as globals, and `pass()`, which lets the scheduler's other threads
    /// run (as `task.deferSelf` does).
    fn lua() -> mlua::Lua {
        let lua = neoc_vm_core::make_engine().unwrap();
        lua.globals().set("client", super::client::open(&lua).unwrap()).unwrap();
        lua.globals().set("server", super::server::open(&lua).unwrap()).unwrap();
        lua.globals().set("net", super::open(&lua).unwrap()).unwrap();
        let queue = lua.create_function(|lua, ()| defer_current(lua)).unwrap();
        let pass: mlua::Function = lua
            .load("local queue = ... return function() queue() coroutine.yield() end")
            .call(queue)
            .unwrap();
        lua.globals().set("pass", pass).unwrap();
        lua
    }

    /// Run `code` as `neoc run` runs a script: on the scheduler, until no work is left.
    fn run(lua: &mlua::Lua, code: &str) {
        let main = lua.load(code).set_name("@main.luau").into_function().unwrap();
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(Scheduler::run(lua, main))
            .unwrap();
    }

    /// The values of the global table `name`, as strings.
    fn strings(lua: &mlua::Lua, name: &str) -> Vec<String> {
        lua.load(format!("local t = {{}} for i, v in {name} do t[i] = tostring(v) end return t"))
            .eval()
            .unwrap()
    }

    /// The tables offer what is built, read-only, as Lute's.
    #[test]
    fn the_tables_hold_only_what_is_built() {
        let lua = lua();
        let keys: String = lua
            .load(
                r#"
                local out = {}
                for _, t in { client, server, net } do
                    local keys = {}
                    for k in t do table.insert(keys, k) end
                    table.sort(keys)
                    table.insert(out, table.concat(keys, ",") .. (if table.isfrozen(t) then "!" else ""))
                end
                return table.concat(out, " ")
                "#,
            )
            .eval()
            .unwrap();
        assert_eq!(keys, "request,websocket! serve! client,server!");
    }

    /// A request reaches the handler as Lute builds it, and what the handler returns (a string, a table, nothing, an
    /// error) comes back as uWebSockets writes it.
    #[test]
    fn a_request_reaches_the_handler_and_its_answer_comes_back() {
        let lua = lua();
        run(
            &lua,
            r#"
            local instance = server.serve({
                port = 0,
                handler = function(req, current)
                    seen = req
                    upgraded = current:upgrade(req)
                    if req.path == "/err" then error("boom", 0) end
                    if req.path == "/teapot" then return { status = 418, body = "tea", headers = { ["x-a"] = 1 } } end
                    if req.path == "/nil" then return nil end
                    if req.path == "/echo" then return { body = req.method .. " " .. req.body } end
                    return "hello"
                end,
            })
            local base = `{instance.hostname}:{instance.port}`
            local r = client.request(base .. "/str?a=1&b=x%20y+z&a=2&c")
            plain = { r.status, r.ok, r.body, r.headers["content-type"] }
            request = { seen.method, seen.path, seen.query.a, seen.query.b, tostring(seen.query.c), seen.headers.accept }
            r = client.request(base .. "/echo", { body = "posted" })
            echo = { r.status, r.body, seen.headers["content-type"] }
            r = client.request(base .. "/teapot")
            teapot = { r.status, r.ok, r.body, r.headers["x-a"] }
            r = client.request(base .. "/err")
            err = { r.status, r.body }
            r = client.request(base .. "/nil")
            none = { r.status, r.body }
            closed = { instance.close(), instance.close() }
            "#,
        );
        assert_eq!(strings(&lua, "plain"), ["200", "true", "hello", "text/html"]);
        assert_eq!(strings(&lua, "request"), ["GET", "/str", "1", "x y z", "nil", "*/*"]);
        assert_eq!(strings(&lua, "echo"), ["200", "POST posted", "application/x-www-form-urlencoded"]);
        assert_eq!(strings(&lua, "teapot"), ["418", "false", "tea", "1"]);
        assert_eq!(strings(&lua, "err"), ["500", "Server error: boom"]);
        assert_eq!(strings(&lua, "none"), ["500", "Handler must return a string or a response table"]);
        assert_eq!(strings(&lua, "closed"), ["true", "false"]);
        let upgraded: bool = lua.load("return upgraded").eval().unwrap();
        assert!(!upgraded, "a plain request cannot be upgraded");
    }

    /// `close` frees the port before it returns, so a server can listen on it again at once; arguments are refused
    /// as Lute refuses them.
    #[test]
    fn closing_frees_the_port_at_once() {
        let lua = lua();
        run(
            &lua,
            r#"
            local first = server.serve({ port = 0, handler = function() return "" end })
            first.close()
            local again = server.serve({ port = first.port, handler = function() return "" end })
            again.close()
            refused = { select(2, pcall(server.serve, 1)), select(2, pcall(server.serve, {})) }
            "#,
        );
        assert_eq!(
            strings(&lua, "refused"),
            [
                "serve requires a handler function or config table",
                "config table requires a handler function, websocket config, or both"
            ]
        );
    }

    /// The handler of an upgrade request runs once, as Lute's does: one that yields, or waits in a host call, is let
    /// go of there (the rest of it never runs) and the request is answered `500 upgrade handler cannot yield`; one
    /// that accepted the upgrade before it yielded is upgraded. A plain request's handler may still wait.
    #[test]
    fn an_upgrade_handler_that_waits_is_answered_500() {
        let lua = lua();
        run(
            &lua,
            r#"
            local base
            local instance = server.serve({
                port = 0,
                handler = function(req, current)
                    if req.path == "/plain" then
                        return "plain"
                    elseif req.path == "/yield" then
                        coroutine.yield()
                        after_yield = true
                    elseif req.path == "/wait" then
                        waited = client.request(base .. "/plain").body
                    else
                        current:upgrade(req)
                        coroutine.yield()
                        after_accept = true
                    end
                end,
                websocket = { open = function(ws) ws:close(4000, "bye") end },
            })
            base = `127.0.0.1:{instance.port}`
            local key = { ["sec-websocket-key"] = "dGhlIHNhbXBsZSBub25jZQ==", ["sec-websocket-version"] = "13" }
            local r = client.request(base .. "/yield", { headers = key })
            yielded = { r.status, r.body }
            r = client.request(base .. "/wait", { headers = key })
            waiting = { r.status, r.body }
            r = client.request(base .. "/plain", { headers = key })
            plain = { r.status, r.body }
            local closed = false
            client.websocket(`ws://{base}/accept`, { onclose = function(code) closed = code end })
            while not closed do pass() end
            accepted = { closed }
            instance.close()
            "#,
        );
        assert_eq!(strings(&lua, "yielded"), ["500", "upgrade handler cannot yield"]);
        assert_eq!(strings(&lua, "waiting"), ["500", "upgrade handler cannot yield"]);
        assert_eq!(strings(&lua, "plain"), ["200", "plain"]);
        assert_eq!(strings(&lua, "accepted"), ["4000"]);
        let rest: (Option<bool>, Option<String>, Option<bool>) =
            lua.load("return after_yield, waited, after_accept").eval().unwrap();
        assert_eq!(rest, (None, None, None), "a handler that stopped never goes on");
    }

    /// A request waiting on a server that never answers is let go of when its thread is closed, whether the scheduler
    /// parked it (a thread of its own) or it yielded to the script that resumed it (a coroutine): its connection is
    /// closed at once, and the run ends.
    #[test]
    fn closing_a_thread_lets_go_of_its_request() {
        use std::io::Read as _;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::Duration;

        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = silent.local_addr().unwrap().port();
        let connected = Arc::new(AtomicUsize::new(0));
        // takes both requests (counted once they have started to arrive), then reads each until the client closes its
        // connection (or 10 s pass)
        let counted = connected.clone();
        let server = std::thread::spawn(move || {
            let mut connections = Vec::new();
            for _ in 0..2 {
                let (mut connection, _) = silent.accept().unwrap();
                connection.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
                let mut first = [0; 4];
                connection.read_exact(&mut first).unwrap();
                connections.push((first, connection));
                counted.fetch_add(1, Ordering::SeqCst);
            }
            connections
                .into_iter()
                .map(|(first, mut connection)| {
                    let mut received = first.to_vec();
                    connection
                        .read_to_end(&mut received)
                        .map(|_| String::from_utf8_lossy(&received).into_owned())
                })
                .collect::<Vec<_>>()
        });
        let lua = lua();
        let count = lua.create_function(move |_, ()| Ok(connected.load(Ordering::SeqCst))).unwrap();
        lua.globals().set("connected", count).unwrap();
        let defer = lua
            .create_function(|lua, body: mlua::Function| {
                let thread = lua.create_thread(body)?;
                neoc_vm_core::scheduler::defer_thread(lua, thread.clone(), mlua::MultiValue::new())?;
                Ok(thread)
            })
            .unwrap();
        lua.globals().set("defer", defer).unwrap();
        let main = lua
            .load(format!(
                r#"
                local url = "127.0.0.1:{port}/"
                local parked = defer(function() client.request(url) done = true end)
                local co = coroutine.create(function() client.request(url) done = true end)
                coroutine.resume(co)
                while connected() < 2 do pass() end
                waiting = {{ coroutine.status(parked), coroutine.status(co) }}
                coroutine.close(parked)
                coroutine.close(co)
                "#
            ))
            .set_name("@main.luau")
            .into_function()
            .unwrap();
        let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        runtime
            .block_on(async {
                tokio::time::timeout(Duration::from_secs(20), Scheduler::run(&lua, main)).await
            })
            .expect("the run ends once the waiting threads are closed")
            .unwrap();
        assert_eq!(strings(&lua, "waiting"), ["suspended", "suspended"]);
        let done: Option<bool> = lua.load("return done").eval().unwrap();
        assert_eq!(done, None);
        // the runtime still runs: only letting go of the requests closed their connections
        for received in server.join().unwrap() {
            let received = received.expect("the connection is closed, not left open");
            assert!(received.starts_with("GET / HTTP/1.1"), "{received}");
        }
        drop(runtime);
    }

    /// A WebSocket both ways: a binary message stays a buffer, the client's text is echoed, and the server's close
    /// reaches both sides with its code and reason.
    #[test]
    fn a_websocket_echoes_and_closes_with_the_servers_code() {
        let lua = lua();
        run(
            &lua,
            r#"
            events = {}
            local instance = server.serve({
                port = 0,
                handler = function(req, current)
                    if current:upgrade(req) then return nil end
                    return "no upgrade"
                end,
                websocket = {
                    message = function(ws, message)
                        table.insert(events, "server " .. typeof(message) .. " " .. ws:send(message))
                        if message == "bye" then ws:close(4001, "done") end
                    end,
                    close = function(_, code, reason) table.insert(events, `server close {code} {reason}`) end,
                },
            })
            local ws
            ws = client.websocket(`ws://127.0.0.1:{instance.port}`, {
                onopen = function() ws:send(buffer.fromstring("ab")) end,
                onmessage = function(message)
                    table.insert(events, "client " .. typeof(message))
                    if typeof(message) == "buffer" then ws:send("bye") end
                end,
                onclose = function(code, reason) table.insert(events, `client close {code} {reason}`) end,
            })
            while #events < 6 do pass() end
            table.sort(events)
            instance.close()
            "#,
        );
        assert_eq!(
            strings(&lua, "events"),
            [
                "client buffer",
                "client close 4001 done",
                "client string",
                "server buffer 2",
                "server close 4001 done",
                "server string 3"
            ]
        );
    }
}
