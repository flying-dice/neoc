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
    /// run (as `task.deferSelf` does). It reads no proxy variables (an empty set in place of the environment's), so
    /// that a proxy in the shell running the tests cannot take loopback requests away from their listeners.
    fn lua() -> mlua::Lua {
        let lua = engine();
        super::client::set_proxy_variables(&lua, std::collections::BTreeMap::new());
        lua
    }

    /// [`lua`], reading its proxy variables from the environment as `@lute/process.env` leaves it.
    fn engine() -> mlua::Lua {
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

    /// What `fail` raised, as text.
    fn refusal<T>(result: neoc_vm_core::lute::LuteResult<T>) -> String {
        match result {
            Err(neoc_vm_core::lute::LuteError::Located(message)) => message,
            _ => String::from("not refused"),
        }
    }

    /// Arguments are read as `luaL_checkstring` and `luaL_typeerrorL` read them: a number is the string it makes, a
    /// missing argument and one of another type are refused in their own words.
    #[test]
    fn arguments_are_read_and_refused_as_luau_reads_them() {
        use mlua::Value;
        let lua = mlua::Lua::new();
        let check = |value: Option<&Value>| super::check_string(&lua, value, 2, "f");
        assert_eq!(check(Some(&Value::Integer(12))).ok(), Some(b"12".to_vec()));
        assert_eq!(check(Some(&Value::Number(1.5))).ok(), Some(b"1.5".to_vec()));
        assert_eq!(refusal(check(None)), "missing argument #2 to 'f' (string expected)");
        assert_eq!(
            refusal(check(Some(&Value::Boolean(true)))),
            "invalid argument #2 to 'f' (string expected, got boolean)"
        );
        let light = Value::LightUserData(mlua::LightUserData(std::ptr::null_mut()));
        assert_eq!(super::type_name(Some(&light)), "userdata");
        assert_eq!(super::type_name(None), "no value");
    }

    /// A payload is binary from a buffer, text from a string or a number, and refused otherwise; text that is not UTF-8
    /// goes in a text frame as it is.
    #[test]
    fn a_payload_is_read_and_framed_as_lute_sends_it() {
        use mlua::Value;
        use tokio_tungstenite::tungstenite::Message;
        let lua = mlua::Lua::new();
        let of = |value: Option<&Value>| super::Payload::of(&lua, value, 1, "send");
        let binary = of(Some(&Value::Buffer(lua.create_buffer(b"ab").unwrap()))).ok().unwrap();
        assert_eq!(binary.len(), 2);
        assert!(matches!(binary.into_message(), Message::Binary(bytes) if bytes.as_ref() == b"ab"));
        let number = of(Some(&Value::Integer(7))).ok().unwrap();
        assert!(matches!(number.into_message(), Message::Text(text) if text.as_str() == "7"));
        let raw = of(Some(&Value::String(lua.create_string(b"\xff").unwrap()))).ok().unwrap();
        assert!(matches!(raw.into_message(), Message::Frame(frame) if frame.payload()[..] == b"\xff"[..]));
        assert_eq!(
            refusal(of(Some(&Value::Table(lua.create_table().unwrap())))),
            "invalid argument #1 to 'send' (string or buffer expected, got table)"
        );
    }

    /// A WebSocket server outside the engine, on a thread and runtime of its own, for one connection: it sends
    /// `greeting` (when there is one) as soon as the upgrade is done and closes, or else waits half a second (so that
    /// a large message backs up in the client) and reads until the client's close frame. Gives its port and what it
    /// saw: `<bytes of messages> then close frame`, or `dropped`.
    fn outside_server(greeting: Option<&'static str>) -> (u16, std::thread::JoinHandle<String>) {
        use futures_util::{SinkExt as _, StreamExt as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                let (socket, _) = listener.accept().await.unwrap();
                let mut ws = tokio_tungstenite::accept_async(socket).await.unwrap();
                if let Some(greeting) = greeting {
                    ws.send(Message::text(greeting)).await.unwrap();
                    let _ = ws.close(None).await;
                    return "greeted".to_owned();
                }
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                let read = async {
                    let mut received = 0;
                    while let Some(frame) = ws.next().await {
                        match frame {
                            Ok(Message::Close(_)) => return format!("{received} then close frame"),
                            Ok(message) => received += message.len(),
                            Err(_) => return "dropped".to_owned(),
                        }
                    }
                    "dropped".to_owned()
                };
                tokio::time::timeout(std::time::Duration::from_secs(10), read)
                    .await
                    .unwrap_or_else(|_| "timed out".to_owned())
            })
        });
        (port, thread)
    }

    use tokio_tungstenite::tungstenite::Message;

    /// A script whose last act is `ws:close()` ends only once what it sent and its close frame are out, even when a
    /// large message is still backed up behind a peer that is slow to read: the peer gets all of it, then a close,
    /// not a dropped connection.
    #[test]
    fn a_close_frame_is_sent_before_the_run_ends() {
        let (port, server) = outside_server(None);
        let lua = lua();
        run(
            &lua,
            &format!(
                r#"local ws = client.websocket("ws://127.0.0.1:{port}", {{ onclose = function(code) closed = code end }})
                ws:send(string.rep("x", 8 * 1024 * 1024))
                ws:close()"#
            ),
        );
        assert_eq!(server.join().unwrap(), format!("{} then close frame", 8 * 1024 * 1024));
        let closed: i64 = lua.load("return closed").eval().unwrap();
        assert_eq!(closed, 1000);
    }

    /// `onopen` comes before a message the server sends at once, and before its close.
    #[test]
    fn onopen_comes_before_the_first_message() {
        for _ in 0..5 {
            let (port, server) = outside_server(Some("hello"));
            let lua = lua();
            run(
                &lua,
                &format!(
                    r#"events = {{}}
                    client.websocket("ws://127.0.0.1:{port}", {{
                        onopen = function() table.insert(events, "open") end,
                        onmessage = function(message) table.insert(events, "message " .. message) end,
                        onclose = function(code) table.insert(events, "close " .. code) end,
                    }})"#
                ),
            );
            assert_eq!(server.join().unwrap(), "greeted");
            assert_eq!(strings(&lua, "events"), ["open", "message hello", "close 1000"]);
        }
    }

    /// A subprotocol the script offers through `headers` reaches the upgrade, as curl sends it.
    #[test]
    fn a_subprotocol_in_the_headers_is_offered() {
        let lua = lua();
        run(
            &lua,
            r#"
            local instance = server.serve({
                port = 0,
                handler = function(req, current)
                    offered = req.headers["sec-websocket-protocol"]
                    current:upgrade(req)
                end,
                websocket = { open = function(ws) ws:close(1000, "") end },
            })
            local done = false
            client.websocket(`ws://127.0.0.1:{instance.port}`, {
                headers = { ["Sec-WebSocket-Protocol"] = "chat", ["X-Other"] = "1" },
                onclose = function() done = true end,
            })
            while not done do pass() end
            instance.close()
            "#,
        );
        let offered: String = lua.load("return offered").eval().unwrap();
        assert_eq!(offered, "chat");
    }

    /// Across a redirect, an explicit method stays on the wire as curl's `CURLOPT_CUSTOMREQUEST` keeps it: a `303`,
    /// `301` or `302` drops the body, a `307` or `308` keeps it; without an explicit method, a body's `POST` becomes a
    /// `GET` after a `303`.
    #[test]
    fn an_explicit_method_survives_a_redirect_as_curl_keeps_it() {
        let lua = lua();
        run(
            &lua,
            r#"
            local instance = server.serve({
                port = 0,
                handler = function(req)
                    local code = tonumber(req.path:match("^/move/(%d+)$"))
                    if code then return { status = code, headers = { location = "/dest" }, body = "" } end
                    return { body = req.method .. " [" .. req.body .. "] " .. tostring(req.headers["content-type"]) }
                end,
            })
            local base = `127.0.0.1:{instance.port}`
            local function go(code, metadata) return client.request(`{base}/move/{code}`, metadata).body end
            results = {
                go(303, { method = "PUT", body = "x" }),
                go(301, { method = "PUT", body = "x" }),
                go(307, { method = "PUT", body = "x" }),
                go(308, { method = "DELETE" }),
                go(303, { body = "x" }),
                go(307, { body = "x" }),
                go(302, {}),
            }
            instance.close()
            "#,
        );
        assert_eq!(
            strings(&lua, "results"),
            [
                "PUT [] nil",
                "PUT [] nil",
                "PUT [x] application/x-www-form-urlencoded",
                "DELETE [] nil",
                "GET [] nil",
                "POST [x] application/x-www-form-urlencoded",
                "GET [] nil",
            ]
        );
    }

    /// A loopback proxy, on a thread and runtime of its own: `CONNECT host:port` opens a tunnel; any other request is
    /// answered `200` with its request line. Gives its port.
    fn outside_proxy() -> u16 {
        use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                while let Ok((socket, _)) = listener.accept().await {
                    tokio::spawn(async move {
                        let mut reader = BufReader::new(socket);
                        let mut first = String::new();
                        reader.read_line(&mut first).await.unwrap();
                        loop {
                            let mut line = String::new();
                            if reader.read_line(&mut line).await.unwrap() == 0 || line == "\r\n" {
                                break;
                            }
                        }
                        let first = first.trim().to_owned();
                        let mut socket = reader.into_inner();
                        if let Some(target) =
                            first.strip_prefix("CONNECT ").and_then(|rest| rest.split(' ').next())
                        {
                            let mut upstream = tokio::net::TcpStream::connect(target).await.unwrap();
                            socket.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await.unwrap();
                            let _ = tokio::io::copy_bidirectional(&mut socket, &mut upstream).await;
                        } else {
                            let body = format!("proxied {first}");
                            let answer =
                                format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len());
                            socket.write_all(answer.as_bytes()).await.unwrap();
                        }
                    });
                }
            });
        });
        port
    }

    /// The proxy variables are honoured as curl honours them: `http_proxy` takes a plain request to the proxy in
    /// absolute form, `no_proxy` sends a host direct, and a WebSocket goes through a `CONNECT` tunnel.
    #[test]
    fn requests_go_through_the_proxy_the_environment_names() {
        let proxy = outside_proxy();
        let lua = lua();
        let variables = [
            ("http_proxy", format!("127.0.0.1:{proxy}")),
            ("ws_proxy", format!("http://127.0.0.1:{proxy}")),
            ("no_proxy", "direct.invalid, .skip.invalid".to_owned()),
        ];
        super::client::set_proxy_variables(
            &lua,
            variables.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        );
        run(
            &lua,
            r#"
            local instance = server.serve({
                port = 0,
                handler = function(req, current)
                    if current:upgrade(req) then return nil end
                    return "direct"
                end,
                websocket = { open = function(ws) ws:send("through") end },
            })
            local proxied = client.request(`127.0.0.1:{instance.port}/path?q=1`).body
            -- the proxy would answer this one; direct, the name does not resolve
            local reached = pcall(client.request, "http://direct.invalid/")
            local message
            client.websocket(`ws://127.0.0.1:{instance.port}`, {
                onmessage = function(m) message = m end,
            })
            while not message do pass() end
            results = { proxied, not reached, message }
            instance.close()
            "#,
        );
        let results = strings(&lua, "results");
        assert!(results[0].starts_with("proxied GET http://127.0.0.1:"), "{results:?}");
        assert!(results[0].ends_with("/path?q=1 HTTP/1.1"), "{results:?}");
        assert_eq!(results[1], "true", "a no_proxy host is not sent to the proxy: {results:?}");
        assert_eq!(results[2], "through");
    }

    /// A request body longer than the server reads is answered 413, and the handler does not run.
    #[test]
    fn a_body_past_the_limit_is_answered_413() {
        let lua = lua();
        run(
            &lua,
            r#"
            local instance = server.serve({ port = 0, handler = function() ran = true return "ran" end })
            local r = client.request(`127.0.0.1:{instance.port}/`, { body = string.rep("x", 64 * 1024 * 1024 + 1) })
            big = { r.status, r.body, tostring(ran) }
            instance.close()
            "#,
        );
        assert_eq!(strings(&lua, "big"), ["413", "Payload Too Large", "nil"]);
    }

    /// Proxy variables a script sets or unsets through `@lute/process.env` are the ones its requests use, as curl
    /// sees Lute's `setenv`.
    #[test]
    fn proxy_variables_set_through_process_env_are_read() {
        let proxy = outside_proxy();
        let lua = engine();
        lua.globals().set("process", neoc_vm_lute_process::open(&lua).unwrap()).unwrap();
        run(
            &lua,
            &format!(
                r#"
                local instance = server.serve({{ port = 0, handler = function() return "direct" end }})
                local url = `127.0.0.1:{{instance.port}}/path`
                -- set in this order so that whatever the shell running the tests holds is overridden
                process.env.no_proxy = "none.invalid"
                process.env.http_proxy = "127.0.0.1:{proxy}"
                local proxied = client.request(url).body
                process.env.no_proxy = "127.0.0.1"
                local bypassed = client.request(url).body
                process.env.no_proxy = "none.invalid"
                process.env.http_proxy = nil
                process.env.all_proxy = nil
                process.env.ALL_PROXY = nil
                local unset = client.request(url).body
                process.env.no_proxy = nil
                results = {{ proxied, bypassed, unset }}
                instance.close()
                "#
            ),
        );
        let results = strings(&lua, "results");
        assert!(results[0].starts_with("proxied GET http://127.0.0.1:"), "{results:?}");
        assert_eq!(results[1..], ["direct", "direct"], "{results:?}");
    }

    /// A server outside the engine that answers each request with `answer(request line, head)` and closes. Gives
    /// its port.
    fn raw_server(answer: fn(&str, &str) -> String) -> u16 {
        use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                while let Ok((socket, _)) = listener.accept().await {
                    let mut reader = BufReader::new(socket);
                    let mut first = String::new();
                    let mut head = String::new();
                    reader.read_line(&mut first).await.unwrap();
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).await.unwrap() == 0 || line == "\r\n" {
                            break;
                        }
                        head.push_str(&line.to_ascii_lowercase());
                    }
                    let mut socket = reader.into_inner();
                    socket.write_all(answer(first.trim(), &head).as_bytes()).await.unwrap();
                    let _ = socket.shutdown().await;
                }
            });
        });
        port
    }

    /// A redirect with two `Location` fields goes to the first, as curl takes it, not to the two joined.
    #[test]
    fn a_redirect_goes_to_the_first_location_field() {
        let port = raw_server(|first, _| {
            let (status, extra, body) = if first.starts_with("GET /start ") {
                ("302 Found", "Location: /dest?a=1\r\nLocation: /elsewhere\r\n", "")
            } else if first.starts_with("GET /dest?a=1 ") {
                ("200 OK", "", "arrived")
            } else {
                ("404 Not Found", "", "lost")
            };
            format!(
                "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
        });
        let lua = lua();
        run(&lua, &format!(r#"result = client.request("127.0.0.1:{port}/start").body"#));
        let result: String = lua.load("return result").eval().unwrap();
        assert_eq!(result, "arrived");
    }

    /// A `Content-Length` the script sets on a request without a body is sent when it is `0` and refused otherwise;
    /// a body a redirect drops takes the script's length with it (the `0` on the next hop is the empty `PUT`'s own).
    #[test]
    fn a_content_length_without_a_body_is_kept_and_checked() {
        let port = raw_server(|first, head| {
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap_or("none")
                .trim()
                .to_owned();
            let (status, extra) = if first.starts_with("PUT /move ") {
                ("303 See Other", "Location: /dest\r\n")
            } else {
                ("200 OK", "")
            };
            let body = format!("{} {length}", first.split(' ').next().unwrap_or_default());
            format!(
                "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
        });
        let lua = lua();
        run(
            &lua,
            &format!(
                r#"
                local base = "127.0.0.1:{port}"
                local zero = client.request(`{{base}}/`, {{ method = "DELETE", headers = {{ ["Content-Length"] = "0" }} }})
                local ok, e = pcall(client.request, `{{base}}/`, {{ method = "DELETE", headers = {{ ["Content-Length"] = "5" }} }})
                local moved = client.request(`{{base}}/move`, {{ method = "PUT", body = "abc", headers = {{ ["Content-Length"] = "3" }} }})
                results = {{ zero.body, tostring(ok), tostring(string.find(e, "Content-Length", 1, true) ~= nil), moved.body }}
                "#
            ),
        );
        assert_eq!(strings(&lua, "results"), ["DELETE 0", "false", "true", "PUT 0"]);
    }

    /// A script that closes a WebSocket whose peer has stopped reading ends anyway: what was queued gets the close
    /// time limit, then the connection is dropped and the run let go; `onclose(1000, "")` has run.
    ///
    /// How much a system takes into its own buffer for a peer that does not read differs: Linux and macOS take a few
    /// MiB, so a 32 MiB message waits in neoc; Windows took the whole message in under 40 ms (CI, December 2026), so
    /// nothing was left queued and the run rightly ended at once. A second message is queued behind it, which waits
    /// on every system while the first fills the buffer unread.
    #[test]
    fn a_close_ends_the_run_when_the_peer_stops_reading() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                let (socket, _) = listener.accept().await.unwrap();
                let ws = tokio_tungstenite::accept_async(socket).await.unwrap();
                // never reads again
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                drop(ws);
            });
        });
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let lua = lua();
            let started = std::time::Instant::now();
            run(
                &lua,
                &format!(
                    r#"local ws = client.websocket("ws://127.0.0.1:{port}", {{ onclose = function(code) closed = code end }})
                    local message = string.rep("x", 32 * 1024 * 1024)
                    ws:send(message)
                    ws:send(message)
                    ws:close()"#
                ),
            );
            let closed: i64 = lua.load("return closed").eval().unwrap();
            let _ = done.send((closed, started.elapsed()));
        });
        let (closed, took) = finished
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("the run never ended: the stalled connection held it");
        assert_eq!(closed, 1000);
        assert!(took >= super::client::CLOSE_TIMEOUT / 2, "the queued message was not given time: {took:?}");
    }

    /// One tokio runtime per VM: `serve` from a runtime other than the one that drives the VM is refused before it
    /// binds, so the port is free at once, and the owner can serve on it. It once bound the socket first and was
    /// refused after, leaving the port bound until the collector freed the server.
    #[test]
    fn a_serve_refused_on_a_second_runtime_leaves_its_port_free() {
        let current = || tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let lua = lua();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        lua.globals().set("port", port).unwrap();
        let owner = current();
        owner.block_on(async {
            // a deferred thread starts the engine's loop on this runtime: it owns the VM from now on
            let thread = lua.create_thread(lua.load("return").into_function().unwrap()).unwrap();
            neoc_vm_core::scheduler::defer_thread(&lua, thread, mlua::MultiValue::new()).unwrap();
        });
        let serve = r#"local s = server.serve({ hostname = "127.0.0.1", port = port, handler = function() end }) s.close()"#;
        let error = current().block_on(lua.load(serve).exec_async()).expect_err("a second runtime served");
        assert!(error.to_string().contains(neoc_vm_core::scheduler::OTHER_RUNTIME), "{error}");
        drop(
            std::net::TcpListener::bind(("127.0.0.1", port)).expect("the refused serve left its port bound"),
        );
        owner.block_on(lua.load(serve).exec_async()).expect("the owner serves on the port");
    }

    /// A `serve` the scheduler refuses only after its bind (another runtime claimed the VM between the early check and
    /// the server's handle, forced here by a test hook) closes its socket before it raises: the port is free at once.
    /// It was held by the server's closures until the collector freed them.
    #[test]
    fn a_serve_refused_after_its_bind_leaves_its_port_free() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let lua = lua();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        lua.globals().set("port", port).unwrap();
        let serve = r#"local s = server.serve({ hostname = "127.0.0.1", port = port, handler = function() end }) s.close()"#;
        super::server::REFUSE_HOLD.with(|refuse| refuse.set(true));
        let error = rt.block_on(lua.load(serve).exec_async()).expect_err("the refusal was forced");
        assert!(error.to_string().contains(neoc_vm_core::scheduler::OTHER_RUNTIME), "{error}");
        drop(
            std::net::TcpListener::bind(("127.0.0.1", port)).expect("the refused serve left its port bound"),
        );
        rt.block_on(lua.load(serve).exec_async()).expect("a serve after it binds the port");
    }
}
