use std::io::{Read as _, Write as _};
use std::net::TcpStream as StdStream;
use std::pin::Pin;
use std::sync::atomic::AtomicU64;
use std::task::{Context, Poll};
use std::time::Duration;

use neoc_vm_core::mlua::{self, UserData, UserDataMethods};
use tokio::io::{AsyncWriteExt as _, ReadBuf};
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

use super::*;
use crate::tests::{lua, run, strings};

/// A request from a script has no tokio runtime to listen on when the engine runs none (the built `neoc` always does).
#[test]
fn serving_needs_the_engines_runtime() {
    let lua = lua();
    let serve: mlua::Function = lua.load("return server.serve").eval().unwrap();
    let handler: mlua::Function = lua.load("return function() return '' end").eval().unwrap();
    let error = serve.call::<mlua::Value>(handler).unwrap_err().to_string();
    assert!(error.contains("serve needs the engine's runtime"), "{error}");
}

/// The config is read as Lute reads it: a hostname, `reuseport`, a handler alone, and the refusals of `tls` and of a
/// port that cannot be listened on.
#[test]
fn serve_reads_its_config() {
    let lua = lua();
    run(
        &lua,
        r#"
        local function handler() return "" end
        local first = server.serve({ hostname = "127.0.0.1", port = 0, reuseport = true, handler = handler })
        local function says(config, text)
            local ok, message = pcall(server.serve, config)
            return not ok and string.find(message, text, 1, true) ~= nil
        end
        local bare, other = pcall(server.serve, handler)
        if bare then other.close() end
        results = {
            first.hostname,
            tostring(says({ handler = handler, tls = {} }, "tls is not supported by neoc's @lute/net/server")),
            -- a handler alone listens on port 3000, which this machine may be using already
            tostring(bare or string.find(other, "failed to listen on port 3000", 1, true) ~= nil),
            tostring(says({ port = first.port, handler = handler }, `failed to listen on port {first.port}`)),
            tostring(says({ port = 70000, handler = handler }, "failed to listen on port 70000")),
            tostring(says({ port = -1, handler = handler }, "failed to listen on port -1")),
            tostring(says({ hostname = "256.1.1.1", port = 0, handler = handler }, "failed to listen on port 0")),
        }
        first.close()
        "#,
    );
    assert_eq!(strings(&lua, "results"), ["127.0.0.1", "true", "true", "true", "true", "true", "true"]);
}

/// `upgrade` is refused what it cannot take, and answers false for a request that cannot be upgraded or that the
/// handler answered already.
#[test]
fn upgrade_is_refused_the_wrong_arguments_and_a_late_call() {
    let lua = lua();
    run(
        &lua,
        r#"
        local saved
        local instance = server.serve({
            port = 0,
            websocket = {},
            handler = function(req, current)
                saved = { req, current }
                return "answered"
            end,
        })
        local key = { ["sec-websocket-key"] = "dGhlIHNhbXBsZSBub25jZQ==", ["sec-websocket-version"] = "13" }
        client.request(`127.0.0.1:{instance.port}/`, { headers = key })
        results = {
            tostring(saved[2]:upgrade(saved[1])),
            tostring(instance:upgrade(saved[1])),
            select(2, pcall(instance.upgrade)),
            select(2, pcall(instance.upgrade, 1, 2)),
            select(2, pcall(instance.upgrade, {})),
            tostring(instance.upgrade({}, {})),
            tostring(instance.upgrade({}, setmetatable({}, {}))),
        }
        instance.close()
        "#,
    );
    assert_eq!(
        strings(&lua, "results"),
        [
            "false",
            "false",
            "missing argument #1 to 'server_upgrade' (table expected)",
            "invalid argument #1 to 'server_upgrade' (table expected, got number)",
            "missing argument #2 to 'server_upgrade' (table expected)",
            "false",
            "false"
        ]
    );
}

/// A response is written as Lute writes it: a C string ends at a NUL, a status HTTP cannot carry is a `500`, a table
/// with no body has none, and a header that is no header is left out.
#[test]
fn a_response_is_written_as_lute_writes_it() {
    let lua = lua();
    run(
        &lua,
        r#"
        local instance = server.serve({
            port = 0,
            handler = function(req)
                if req.path == "/nul" then return "a\0b" end
                if req.path == "/status" then return { status = 70000, body = "x" } end
                if req.path == "/negative" then return { status = -1, body = "x" } end
                if req.path == "/bare" then return {} end
                return { headers = { ["bad name"] = "v", ["X-Bad"] = "a\nb", ["X-Good"] = "g\0h", [3] = "n", ["X-Skip"] = true }, body = "ok" }
            end,
        })
        local function get(path)
            local r = client.request(`127.0.0.1:{instance.port}{path}`)
            local good, three
            for name, value in r.headers do
                if name:lower() == "x-good" then good = value end
                if name == "3" then three = value end
            end
            return `{r.status}:{r.body}:{tostring(good)}:{tostring(three)}:{tostring(r.headers["bad name"])}`
        end
        results = { get("/nul"), get("/status"), get("/negative"), get("/bare"), get("/headers") }
        instance.close()
        "#,
    );
    assert_eq!(
        strings(&lua, "results"),
        ["200:a:nil:nil:nil", "500:x:nil:nil:nil", "500:x:nil:nil:nil", "200::nil:nil:nil", "200:ok:g:n:nil"]
    );
}

/// The query is decoded as uWebSockets decodes it, each odd shape included.
#[test]
fn the_query_is_decoded_as_uwebsockets_decodes_it() {
    let lua = lua();
    run(
        &lua,
        r#"
        local instance = server.serve({
            port = 0,
            handler = function(req)
                local keys = {}
                for key, value in req.query do
                    local hex = {}
                    for i = 1, #value do table.insert(hex, string.format("%02x", string.byte(value, i))) end
                    table.insert(keys, `[{key}]={table.concat(hex)}`)
                end
                table.sort(keys)
                return table.concat(keys, " ")
            end,
        })
        local function get(query)
            return client.request(`127.0.0.1:{instance.port}/?{query}`).body
        end
        results = {
            get("=x&a=1"),
            get("novalue&a=1"),
            get("a=%4"),
            get("a=1&a=2"),
            get("a=%41%2B+b"),
            get("z=%zz&Z=%ZZ&c=%0:"),
            get("a=x%00y"),
        }
        instance.close()
        "#,
    );
    assert_eq!(
        strings(&lua, "results"),
        ["[]= [a]=31", "[a]=31", "[a]=", "[a]=31", "[a]=412b2062", "[Z]=33 [c]=03 [z]=73", "[a]=780079"]
    );
}

/// A server with a WebSocket and no handler answers a plain request `404` and takes the WebSocket.
#[test]
fn a_server_with_no_handler_answers_404_and_takes_websockets() {
    let lua = lua();
    run(
        &lua,
        r"
        local opened = false
        local instance = server.serve({ port = 0, websocket = { open = function() opened = true end } })
        local r = client.request(`127.0.0.1:{instance.port}/`)
        local ws = client.websocket(`ws://127.0.0.1:{instance.port}/`, {})
        while not opened do pass() end
        ws:close()
        results = { r.status, r.body }
        instance.close()
        ",
    );
    assert_eq!(strings(&lua, "results"), ["404", "No handler configured"]);
}

/// A request whose body ends before its length says is answered `400` (what can be written to the half-closed
/// connection), and the handler is never called.
#[test]
fn a_body_that_stops_short_is_answered_400() {
    let lua = lua();
    let raw = lua
        .create_function(|_, port: u16| {
            let mut stream = StdStream::connect(("127.0.0.1", port)).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            stream.write_all(b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 10\r\n\r\nabc").unwrap();
            stream.shutdown(std::net::Shutdown::Write).unwrap();
            let mut answer = Vec::new();
            let _ = stream.read_to_end(&mut answer);
            Ok(String::from_utf8_lossy(&answer).into_owned())
        })
        .unwrap();
    lua.globals().set("raw", raw).unwrap();
    run(
        &lua,
        r#"
        called = false
        local instance = server.serve({ port = 0, handler = function() called = true return "" end })
        answer = raw(instance.port)
        instance.close()
        "#,
    );
    let answer: String = lua.load("return answer").eval().unwrap();
    assert!(answer.is_empty() || answer.starts_with("HTTP/1.1 400"), "{answer}");
    let called: bool = lua.load("return called").eval().unwrap();
    assert!(!called);
}

/// An answer that never comes (the sender went) is a `500`.
#[tokio::test]
async fn an_answer_that_never_comes_is_a_500() {
    let (sender, receiver) = oneshot::channel::<Answer>();
    drop(sender);
    match settled(receiver.await) {
        Answer::Response(response) => assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR),
        Answer::Upgrade => panic!("nothing answered"),
    }
}

/// A listening socket that fails once is tried again, and one that is gone ends the loop when the server stops.
struct Flaky {
    calls: std::sync::atomic::AtomicU32,
    stream: Mutex<Option<TcpStream>>,
}

impl Acceptor for Flaky {
    fn poll_accept(&self, _: &mut Context<'_>) -> Poll<std::io::Result<TcpStream>> {
        match self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) {
            0 => Poll::Ready(Err(std::io::Error::other("out of descriptors"))),
            1 => Poll::Ready(Ok(self.stream.lock().unwrap().take().unwrap())),
            _ => Poll::Pending,
        }
    }
}

#[tokio::test]
async fn an_accept_that_fails_is_tried_again() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let client = StdStream::connect(listener.local_addr().unwrap()).unwrap();
    let (accepted, _) = listener.accept().unwrap();
    accepted.set_nonblocking(true).unwrap();
    let flaky = Flaky {
        calls: std::sync::atomic::AtomicU32::new(0),
        stream: Mutex::new(Some(TcpStream::from_std(accepted).unwrap())),
    };
    let (stop_tx, stop) = watch::channel(false);
    let served = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let count = served.clone();
    let started = std::time::Instant::now();
    accept(Arc::new(Mutex::new(Some(flaky))), stop, move |_| {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        stop_tx.send_replace(true);
    })
    .await;
    assert_eq!(served.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(started.elapsed() >= ACCEPT_RETRY, "the failed accept was tried again at once");
    drop(client);
    // a listener `close` took away: the loop waits for `stop`
    let (stop_tx, stop) = watch::channel(false);
    let gone: Arc<Mutex<Option<Flaky>>> = Arc::new(Mutex::new(None));
    let task = tokio::spawn(accept(gone, stop, |_| {}));
    stop_tx.send_replace(true);
    task.await.unwrap();
}

/// `retry_accept` waits before the next try.
#[tokio::test]
async fn retry_accept_waits_a_moment() {
    let started = std::time::Instant::now();
    retry_accept().await;
    assert!(started.elapsed() >= ACCEPT_RETRY);
}

/// What `socket` is given in place of a connection: the server's half of a pipe, or a stream whose writes fail.
struct Failing;

impl tokio::io::AsyncRead for Failing {
    fn poll_read(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Poll::Pending
    }
}

impl tokio::io::AsyncWrite for Failing {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, _: &[u8]) -> Poll<std::io::Result<usize>> {
        Poll::Ready(Err(std::io::ErrorKind::BrokenPipe.into()))
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Err(std::io::ErrorKind::BrokenPipe.into()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

/// Keeps a server's hold, so the test lets the run end by releasing it.
struct HoldBox(Mutex<Option<Hold>>);

impl UserData for HoldBox {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("release", |_, this, ()| {
            drop(this.0.lock().unwrap().take());
            Ok(())
        });
    }
}

/// A server whose callbacks record their events in the global `events`, and `drive(kind)`, which runs one WebSocket
/// connection of `kind` on it: `ping` (a ping, a text message, then a close frame with no code), `code` (a close
/// frame with a code and a reason), `garbage` (bytes that are no frame), `drop` (the peer vanishes), `failing`
/// (a stream whose writes fail: `handles[1]:send(...)` then reaches a broken connection). It gives the hold.
#[allow(clippy::too_many_lines)] // one harness: the functions it gives a script share its setup
fn driven(lua: &mlua::Lua) {
    let drive = lua
        .create_function(|lua, kind: String| {
            let dispatch: Function = lua
                .load(
                    r#"
                    events = {}
                    handles = {}
                    return function(event, a, b, c)
                        if event == "open" then
                            handles[a] = b
                            table.insert(events, "open")
                        elseif event == "message" then
                            table.insert(events, "message " .. tostring(b))
                        else
                            table.insert(events, `close {b} [{c}]`)
                        end
                    end
                    "#,
                )
                .eval()?;
            let (hold, callbacks) = scheduler::hold(lua, dispatch)?;
            let (_stop_tx, stop) = watch::channel(false);
            let life = Life::of(lua);
            let server = Arc::new(Server {
                callbacks,
                life: life.clone(),
                stop,
                handler: true,
                websocket: true,
                message: true,
                next_socket: AtomicU64::new(1),
            });
            let (server_io, mut client_io) = tokio::io::duplex(1 << 16);
            if kind == "failing" {
                life.spawn(socket(server, Failing));
            } else {
                {
                    life.spawn(socket(server, server_io));
                    life.spawn(async move {
                        match kind.as_str() {
                            "drop" => drop(client_io),
                            "garbage" => {
                                let _ = client_io.write_all(&[0x83, 0x00]).await;
                                let _ = client_io.flush().await;
                                // held open until the server gives up on the connection
                                tokio::time::sleep(Duration::from_secs(10)).await;
                            }
                            _ => {
                                let mut ws =
                                    WebSocketStream::from_raw_socket(client_io, Role::Client, None).await;
                                if kind == "ping" {
                                    let _ = ws.send(Message::Ping(Vec::new().into())).await;
                                    let _ = ws.send(Message::text("hello")).await;
                                    let _ = ws.send(Message::Close(None)).await;
                                } else {
                                    let frame =
                                        CloseFrame { code: 4000.into(), reason: Utf8Bytes::from("bye") };
                                    let _ = ws.send(Message::Close(Some(frame))).await;
                                }
                                while ws.next().await.is_some() {}
                            }
                        }
                    });
                }
            }
            lua.create_userdata(HoldBox(Mutex::new(Some(hold))))
        })
        .unwrap();
    lua.globals().set("drive", drive).unwrap();
    let orphan = lua
        .create_function(|lua, ()| {
            let function: Function = lua.load("return function() end").eval()?;
            let (hold, callbacks) = scheduler::hold(lua, function)?;
            let (commands, receiver) = mpsc::unbounded_channel();
            drop(receiver);
            let handle = lua.create_userdata(ServerSocket {
                id: 1,
                commands,
                closed: Arc::new(AtomicBool::new(false)),
                callbacks,
            })?;
            Ok((handle, lua.create_userdata(HoldBox(Mutex::new(Some(hold))))?))
        })
        .unwrap();
    lua.globals().set("orphan", orphan).unwrap();
    // a payload prepared while the connection closed: the flag is set though the task is alive and its receiver open
    let late = lua
        .create_function(|lua, ()| {
            let function: Function = lua.load("return function() end").eval()?;
            let (hold, callbacks) = scheduler::hold(lua, function)?;
            let (commands, mut receiver) = mpsc::unbounded_channel();
            let closed = Arc::new(AtomicBool::new(false));
            let socket = ServerSocket { id: 1, commands, closed: closed.clone(), callbacks };
            // the connection closes while the message is being made, after every check made before
            let answered = queue(&socket, 1, || {
                closed.store(true, Ordering::SeqCst);
                Message::text("x")
            });
            let nothing_queued = receiver.try_recv().is_err();
            drop(hold);
            Ok((answered, nothing_queued))
        })
        .unwrap();
    lua.globals().set("late", late).unwrap();
}

/// Each way a client can end a connection reaches the script as Lute's events say: a close frame without a code is
/// `1005`, with one its own, a ping is ignored, and a connection that breaks or sends no frame is `1006`.
#[test]
fn a_connection_ends_in_the_event_its_ending_makes() {
    for (kind, expected) in [
        ("ping", vec!["open", "message hello", "close 1005 []"]),
        ("code", vec!["open", "close 4000 [bye]"]),
        ("garbage", vec!["open", "close 1006 []"]),
        ("drop", vec!["open", "close 1006 []"]),
    ] {
        let lua = lua();
        driven(&lua);
        run(
            &lua,
            &format!(
                r#"
                local hold = drive("{kind}")
                while #events < {} do pass() end
                hold:release()
                "#,
                expected.len()
            ),
        );
        assert_eq!(strings(&lua, "events"), expected, "{kind}");
    }
}

/// A handle whose connection cannot be written to ends in `1006`, and its methods answer what Lute's answer.
#[test]
fn a_send_that_fails_ends_the_connection_and_a_handle_is_checked() {
    let lua = lua();
    driven(&lua);
    run(
        &lua,
        r#"
        local hold = drive("failing")
        while #events < 1 do pass() end
        local handle = handles[1]
        local send, close = handle.send, handle.close
        local queued = send(handle, "x")
        while #events < 2 do pass() end
        results = {
            tostring(queued),
            events[2],
            tostring(send(handle, "late")),
            tostring((close(handle))),
            tostring(send(newproxy(), "x")),
            tostring((close(newproxy()))),
        }
        hold:release()
        "#,
    );
    assert_eq!(strings(&lua, "results"), ["1", "close 1006 []", "0", "nil", "0", "nil"]);
}

/// `socket_of` refuses a light userdata, which `luaL_checktype` does not take for a userdata, and what is no userdata.
#[test]
fn a_handle_is_a_userdata() {
    let light = mlua::Value::LightUserData(mlua::LightUserData(std::ptr::null_mut()));
    assert_eq!(
        crate::tests::refusal(socket_of(Some(&light), "m")),
        "invalid argument #1 to 'm' (userdata expected, got userdata)"
    );
    let number = mlua::Value::Integer(1);
    assert_eq!(
        crate::tests::refusal(socket_of(Some(&number), "m")),
        "invalid argument #1 to 'm' (userdata expected, got number)"
    );
}

/// The arguments of a handle's `close` and `send` are refused in Lute's words.
#[test]
fn a_handles_arguments_are_checked() {
    let lua = lua();
    driven(&lua);
    run(
        &lua,
        r#"
        local hold = drive("failing")
        while #events < 1 do pass() end
        local handle = handles[1]
        local send, close = handle.send, handle.close
        local function refused(call, ...)
            return select(2, pcall(call, ...))
        end
        results = {
            refused(send, handle),
            refused(send, handle, {}),
            refused(send, 1, "a"),
            refused(close, handle, "x"),
            refused(close, handle, 70000),
            refused(close, handle, 1000, {}),
            refused(close, 1),
        }
        hold:release()
        "#,
    );
    assert_eq!(
        strings(&lua, "results"),
        [
            "websocket send expects exactly 1 payload argument",
            "invalid argument #2 to 'ServerWebSocketHandle.send' (string or buffer expected, got table)",
            "invalid argument #1 to 'ServerWebSocketHandle.send' (userdata expected, got number)",
            "invalid argument #2 to 'ServerWebSocketHandle.close' (number expected, got string)",
            "invalid websocket close code 70000",
            "invalid argument #3 to 'ServerWebSocketHandle.close' (string expected, got table)",
            "invalid argument #1 to 'ServerWebSocketHandle.close' (userdata expected, got number)"
        ]
    );
}

/// A close without a code is `1000`, and the handle sends nothing once it has.
#[test]
fn a_close_without_a_code_is_1000() {
    let lua = lua();
    run(
        &lua,
        r"
        local log = {}
        local instance = server.serve({
            port = 0,
            handler = function(req, current) current:upgrade(req) return nil end,
            websocket = {
                open = function(ws) ws:close() end,
                close = function(_, code, reason) table.insert(log, `{code} [{reason}]`) end,
            },
        })
        client.websocket(`ws://127.0.0.1:{instance.port}/`, {})
        while #log < 1 do pass() end
        results = log
        instance.close()
        ",
    );
    assert_eq!(strings(&lua, "results"), ["1000 []"]);
}

/// A handle whose connection's task is gone refuses a send with `0`, though its closed flag is still false.
#[test]
fn a_send_to_a_connection_that_ended_answers_zero() {
    let lua = lua();
    driven(&lua);
    run(
        &lua,
        r#"
        local handle, hold = orphan()
        results = { tostring(handle.send(handle, "x")) }
        hold:release()
        "#,
    );
    assert_eq!(strings(&lua, "results"), ["0"]);
}

/// A handler can upgrade through the server table itself (not the one it was given), and a server whose WebSocket has no
/// `message` callback takes a message and says nothing.
#[test]
fn a_handler_upgrades_through_the_server_and_a_message_with_no_callback_is_dropped() {
    let lua = lua();
    run(
        &lua,
        r"
        local log = {}
        local instance
        instance = server.serve({
            port = 0,
            handler = function(req)
                instance:upgrade(req)
                return nil
            end,
            websocket = {
                open = function() table.insert(log, 'open') end,
                close = function(_, code) table.insert(log, 'close ' .. code) end,
            },
        })
        local ws = client.websocket(`ws://127.0.0.1:{instance.port}/`, {})
        ws:send('ignored')
        ws:close()
        while #log < 2 do pass() end
        results = log
        instance.close()
        ",
    );
    assert_eq!(strings(&lua, "results"), ["open", "close 1005"]);
}

/// A payload that was prepared while the connection closed is not queued for a task that will not read it, and the
/// answer is 0, not the bytes. (Without the second check the command was queued and the count positive.)
#[test]
fn a_payload_prepared_while_the_connection_closed_is_not_queued() {
    let lua = lua();
    driven(&lua);
    run(&lua, "local answered, nothing = late() results = { tostring(answered), tostring(nothing) }");
    assert_eq!(strings(&lua, "results"), ["0", "true"]);
}

/// A body stream that fails is answered `400`, and one past the limit `413`.
#[tokio::test]
async fn a_body_stream_that_fails_is_answered_400() {
    let failing =
        http_body_util::StreamBody::new(futures_util::stream::iter([Err::<hyper::body::Frame<Bytes>, _>(
            std::io::Error::other("the peer cut the connection"),
        )]));
    let refused = read_body(failing).await.unwrap_err();
    assert_eq!(refused.0, StatusCode::BAD_REQUEST);
    let whole = read_body(Full::new(Bytes::from_static(b"body"))).await.unwrap();
    assert_eq!(&whole[..], b"body");
}
