use super::*;

fn variables(pairs: &[(&str, &str)]) -> ProxyVariables {
    ProxyVariables(Some(Arc::new(pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect())))
}

fn chosen(variables: &ProxyVariables, url: &str) -> Option<String> {
    let url = url::Url::parse(url).unwrap();
    variables.proxy_for(&url).unwrap().map(|proxy| format!("{proxy:?}"))
}

/// A connection that cannot be made reads as curl's error buffer: the host as the URL names it (an IPv6 address
/// without its brackets), the port it names or the scheme's, and how long the attempt took.
#[test]
fn a_failed_connection_is_worded_as_curl_words_it() {
    let words = |url: &str, reason: &str| {
        curl_connect_error(&url::Url::parse(url).unwrap(), reason, Duration::from_millis(7))
    };
    assert_eq!(
        words("http://127.0.0.1:1/", "tcp connect error: Connection refused (os error 61)"),
        "Failed to connect to 127.0.0.1 port 1 after 7 ms: Could not connect to server"
    );
    assert_eq!(
        words("https://[::1]/x", "tcp connect error"),
        "Failed to connect to ::1 port 443 after 7 ms: Could not connect to server"
    );
    assert_eq!(
        words("http://nothere.invalid/", "dns error: failed to lookup address information"),
        "Could not resolve host: nothere.invalid"
    );
}

/// A request to a port nothing listens on fails with curl's words, after `network request failed: `.
#[test]
fn a_refused_request_fails_with_curls_words() {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let lua = neoc_vm_core::make_engine().unwrap();
    set_proxy_variables(&lua, BTreeMap::new());
    lua.globals().set("client", open(&lua).unwrap()).unwrap();
    let main = lua
        .load(format!(
            "local ok, e = pcall(client.request, 'http://127.0.0.1:{port}/')\nrefused = string.gsub(e, '%d+ ms', 'n ms')"
        ))
        .into_function()
        .unwrap();
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(neoc_vm_core::scheduler::Scheduler::run(&lua, main))
        .unwrap();
    let refused: String = lua.globals().get("refused").unwrap();
    assert_eq!(
        refused,
        format!(
            "network request failed: Failed to connect to 127.0.0.1 port {port} after n ms: Could not connect to server"
        )
    );
}

#[test]
fn the_proxy_is_chosen_as_curl_chooses_it() {
    let env = variables(&[("http_proxy", "h:1"), ("HTTPS_PROXY", "s:2"), ("ALL_PROXY", "a:3")]);
    assert!(chosen(&env, "http://x.example/").unwrap().contains("h:1"));
    assert!(chosen(&env, "https://x.example/").unwrap().contains("s:2"));
    assert!(chosen(&env, "ws://x.example/").unwrap().contains("a:3"));
    // curl never reads HTTP_PROXY in upper case
    let upper = variables(&[("HTTP_PROXY", "h:1")]);
    assert_eq!(chosen(&upper, "http://x.example/"), None);
    // lower case wins, and an empty value is unset
    let both = variables(&[("https_proxy", "lower:1"), ("HTTPS_PROXY", "upper:2"), ("all_proxy", "")]);
    assert!(chosen(&both, "https://x.example/").unwrap().contains("lower:1"));
    assert_eq!(chosen(&both, "http://x.example/"), None);
    // a proxy that is not http:// is refused, not silently skipped
    let socks = variables(&[("http_proxy", "socks5://s:1")]);
    assert!(socks.proxy_for(&url::Url::parse("http://x.example/").unwrap()).is_err());
}

/// A proxy address that is not valid is reported by the variable that holds it, never by its value.
#[test]
fn a_bad_proxy_is_named_by_its_variable_not_its_value() {
    for (name, spec) in [
        ("http_proxy", "socks5://user:s3cr3t@s:1"),
        ("HTTPS_PROXY", "http://user:s3cr3t@proxy.example:99999"),
        ("ALL_PROXY", "http://user:s3cr3t@"),
    ] {
        let env = variables(&[(name, spec)]);
        let url = if name == "HTTPS_PROXY" { "https://x.example/" } else { "http://x.example/" };
        let error = env.proxy_for(&url::Url::parse(url).unwrap()).err().unwrap().to_string();
        assert!(error.contains(&format!("`{name}`")), "{error}");
        assert!(!error.contains("s3cr3t") && !error.contains("user"), "{error}");
    }
}

#[test]
fn no_proxy_covers_names_subdomains_addresses_and_ranges() {
    let covers = |list: &str, url: &str| {
        let url = url::Url::parse(url).unwrap();
        no_proxy_covers(list, &url.host().unwrap())
    };
    assert!(covers("*", "http://anything.example/"));
    // as curl: `*` bypasses only as the whole list; among other entries it matches nothing
    assert!(!covers("localhost,*", "http://anything.example/"));
    assert!(!covers("* localhost", "http://10.0.0.1/"));
    assert!(covers("localhost,*", "http://localhost/"));
    assert!(covers("example.com", "http://example.com/"));
    assert!(covers("example.com", "http://www.EXAMPLE.com/"));
    assert!(covers(".example.com", "http://www.example.com/"));
    assert!(!covers("example.com", "http://notexample.com/"));
    assert!(covers("a.invalid, example.com", "http://example.com./"));
    // curl splits at commas alone and reads the first token of an entry: a space does not start another entry, and
    // brackets are no part of an address
    assert!(!covers("a.invalid example.com", "http://example.com/"));
    assert!(covers("example.com other", "http://example.com/"));
    assert!(covers("127.0.0.1 other", "http://127.0.0.1/"));
    assert!(!covers("other 127.0.0.1", "http://127.0.0.1/"));
    assert!(!covers("127.0.0.1other", "http://127.0.0.1/"));
    assert!(covers(" 127.0.0.1 ,x", "http://127.0.0.1/"));
    // a character where curl expects a comma ends the reading (checked against the pinned Lute)
    assert!(!covers("other junk,127.0.0.1", "http://127.0.0.1/"));
    assert!(!covers("other,junk 127.0.0.1", "http://127.0.0.1/"));
    assert!(!covers("x, other junk,127.0.0.1", "http://127.0.0.1/"));
    assert!(covers("other ,127.0.0.1", "http://127.0.0.1/"));
    assert!(covers("other,127.0.0.1 junk", "http://127.0.0.1/"));
    assert!(covers("127.0.0.1 junk,other", "http://127.0.0.1/"));
    assert!(!covers("[::1]", "http://[::1]/"));
    assert!(covers("127.0.0.1", "http://127.0.0.1:8080/"));
    assert!(!covers("127.0.0.1", "http://127.0.0.2/"));
    assert!(covers("10.0.0.0/8", "http://10.1.2.3/"));
    assert!(!covers("10.0.0.0/8", "http://11.1.2.3/"));
    assert!(covers("::1", "http://[::1]/"));
    assert!(covers("fd00::/8", "http://[fd12::1]/"));
    assert!(!covers("[fd00::]/8", "http://[fd12::1]/"));
    assert!(!covers("example.com", "http://127.0.0.1/"));
    // a range that is not one, and one of the other family or past its length, covers nothing
    assert!(!covers("10.0.0.0/abc", "http://10.1.1.1/"));
    assert!(!covers("10.0.0.0/33", "http://10.1.1.1/"));
    assert!(!covers("::1/8", "http://10.0.0.1/"));
    let env = variables(&[("http_proxy", "h:1"), ("NO_PROXY", "skip.example")]);
    assert_eq!(chosen(&env, "http://a.skip.example/"), None);
    assert!(chosen(&env, "http://other.example/").is_some());
}

use crate::tests::{lua, run, strings};

/// A redirect that cannot be followed fails the request, in curl's words for a chain that does not end and neoc's for
/// a `Location` that is no URL to follow.
#[test]
fn a_redirect_that_cannot_be_followed_fails_the_request() {
    let lua = lua();
    run(
        &lua,
        r#"
        local hops = 0
        local instance = server.serve({
            port = 0,
            handler = function(req)
                if req.path == "/ftp" then
                    return { status = 302, headers = { Location = "ftp://example.invalid/x" } }
                elseif req.path == "/broken" then
                    return { status = 301, headers = { Location = "http://[" } }
                elseif req.path == "/bytes" then
                    return { status = 302, headers = { Location = "\255\254" } }
                end
                hops += 1
                return { status = 302, headers = { Location = "/loop" } }
            end,
        })
        local function failure(path)
            local ok, message = pcall(client.request, `127.0.0.1:{instance.port}{path}`)
            return tostring(ok) .. " " .. string.gsub(message, "port %d+", "port <port>")
        end
        results = { failure("/loop"), tostring(hops), failure("/ftp"), failure("/broken"), failure("/bytes") }
        instance.close()
        "#,
    );
    assert_eq!(
        strings(&lua, "results"),
        [
            "false network request failed: Maximum (30) redirects followed",
            "31",
            "false network request failed: the 302 response's Location is a ftp: URL; only http:// and https:// redirects are followed",
            "false network request failed: the 301 response's Location is not a valid URL: invalid IPv6 address",
            "false network request failed: the 302 response's Location is not valid UTF-8"
        ]
    );
}

/// A hop to another origin drops the credentials, and one to the same origin keeps them.
#[test]
fn a_hop_to_another_origin_drops_the_credentials() {
    let lua = lua();
    run(
        &lua,
        r#"
        local seenA, seenB
        local b = server.serve({ port = 0, handler = function(req) seenB = req return "b" end })
        local a = server.serve({
            port = 0,
            handler = function(req)
                if req.path == "/same" then
                    return { status = 302, headers = { Location = "/landed" } }
                elseif req.path == "/landed" then
                    seenA = req
                    return "a"
                end
                return { status = 302, headers = { Location = `http://127.0.0.1:{b.port}/landed` } }
            end,
        })
        local function names(headers)
            local found = {}
            for name in headers do
                if name ~= "host" then table.insert(found, name) end
            end
            table.sort(found)
            return table.concat(found, ",")
        end
        local sent = { Authorization = "x", Cookie = "a=b", ["Proxy-Authorization"] = "p", Origin = "o", ["X-Keep"] = "k" }
        client.request(`127.0.0.1:{a.port}/same`, { headers = sent })
        client.request(`127.0.0.1:{a.port}/other`, { headers = sent })
        results = { names(seenA.headers), names(seenB.headers) }
        a.close()
        b.close()
        "#,
    );
    assert_eq!(
        strings(&lua, "results"),
        ["accept,authorization,cookie,origin,proxy-authorization,x-keep", "accept,x-keep"]
    );
}

/// A handle is a userdata; a light userdata is refused, as `luaL_checktype` refuses it.
#[test]
fn a_connection_handle_is_a_userdata() {
    let light = Value::LightUserData(mlua::LightUserData(std::ptr::null_mut()));
    assert_eq!(
        crate::tests::refusal(handle_of(Some(&light), "m")),
        "invalid argument #1 to 'm' (userdata expected, got userdata)"
    );
    assert_eq!(
        crate::tests::refusal(handle_of(Some(&Value::Integer(1)), "m")),
        "invalid argument #1 to 'm' (userdata expected, got number)"
    );
}

/// The handle's methods refuse what Lute refuses, and a connection that cannot be made says so.
#[test]
fn a_connections_handle_and_options_are_checked() {
    let lua = lua();
    run(
        &lua,
        r#"
        local instance = server.serve({
            port = 0,
            handler = function(req, current) current:upgrade(req) return nil end,
            websocket = {},
        })
        local ws = client.websocket(`ws://127.0.0.1:{instance.port}/`, { onopen = 1, onmessage = "x" })
        local function refused(call, ...)
            return select(2, pcall(call, ...))
        end
        local first = {
            refused(ws.send, ws),
            refused(ws.send, ws, {}),
            refused(ws.send, 1, "a"),
            refused(ws.close, 1),
            refused(ws.send, newproxy(), "a"),
            refused(ws.close, newproxy()),
        }
        ws:close()
        first[7] = refused(ws.send, ws, "late")
        local port = instance.port
        instance.close()
        -- the system words a refusal its own way (`Connection refused`, Winsock's `actively refused it`): it must be a
        -- refusal, and is then written the same everywhere
        local message = refused(client.websocket, `ws://127.0.0.1:{port}/`)
        first[8] = if string.find(string.lower(message), "refused", 1, true)
            then (string.gsub(message, "tcp connect error: .*$", "tcp connect error: <refused>"))
            else message
        results = first
        "#,
    );
    assert_eq!(
        strings(&lua, "results"),
        [
            "websocket send expects exactly 1 payload argument",
            "invalid argument #2 to 'WebSocketHandle.send' (string or buffer expected, got table)",
            "invalid argument #1 to 'WebSocketHandle.send' (userdata expected, got number)",
            "invalid argument #1 to 'WebSocketHandle.close' (userdata expected, got number)",
            "Invalid or closed websocket",
            "Invalid websocket",
            "Invalid or closed websocket",
            "websocket connect failed: tcp connect error: <refused>"
        ]
    );
}

/// What an outside WebSocket server does with its one connection once the upgrade is done.
#[derive(Clone)]
enum Peer {
    /// A ping, then a text message, then it waits for the client's close frame.
    Pings,
    /// It reads nothing and resets the connection once the script says so with `go()`, which the script does only after
    /// `websocket` has returned, so the client has read the whole upgrade answer first. (A reset sent before that
    /// fails the connect on Windows, where an RST discards what the client had not yet read; macOS and Linux deliver
    /// the answer first.) The script may also have a large send in flight.
    ResetsWhenTold(Arc<std::sync::atomic::AtomicBool>),
    /// It sends a greeting after a moment and waits for the close.
    GreetsLater,
}

fn outside_peer(peer: Peer) -> (u16, std::thread::JoinHandle<()>) {
    use futures_util::{SinkExt as _, StreamExt as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let thread = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async move {
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            let (socket, _) = listener.accept().await.unwrap();
            if matches!(peer, Peer::ResetsWhenTold(_)) {
                // an abortive close (RST) is what the resetting peer needs; the deprecation is about blocking on drop,
                // which a test thread may
                #[allow(deprecated)]
                socket.set_linger(Some(Duration::ZERO)).unwrap();
            }
            let mut ws = tokio_tungstenite::accept_async(socket).await.unwrap();
            match peer {
                Peer::ResetsWhenTold(told) => {
                    while !told.load(std::sync::atomic::Ordering::SeqCst) {
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                }
                Peer::Pings => {
                    ws.send(Message::Ping(Vec::new().into())).await.unwrap();
                    ws.send(Message::text("after the ping")).await.unwrap();
                    let _ = tokio::time::timeout(Duration::from_secs(10), async {
                        while ws.next().await.is_some() {}
                    })
                    .await;
                }
                Peer::GreetsLater => {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    ws.send(Message::text("late greeting")).await.unwrap();
                    // the script has no handle left to close with: the peer ends the connection
                    let _ = ws.close(None).await;
                    let _ = tokio::time::timeout(Duration::from_secs(10), async {
                        while ws.next().await.is_some() {}
                    })
                    .await;
                }
            }
        });
    });
    (port, thread)
}

/// A peer that resets once the script says so, and the `go()` the script says it with.
fn resetting_peer(lua: &mlua::Lua) -> (u16, std::thread::JoinHandle<()>) {
    let told = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let found = outside_peer(Peer::ResetsWhenTold(told.clone()));
    let go = lua
        .create_function(move |_, ()| {
            told.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        })
        .unwrap();
    lua.globals().set("go", go).unwrap();
    found
}

/// A ping from the peer is answered by the library and is no message; the text after it arrives.
#[test]
fn a_ping_is_no_message() {
    let (port, peer) = outside_peer(Peer::Pings);
    let lua = lua();
    run(
        &lua,
        &format!(
            r#"
            got = {{}}
            local ws
            ws = client.websocket("ws://127.0.0.1:{port}", {{ onmessage = function(m) table.insert(got, m) ws:close() end }})
            while #got < 1 do pass() end
            "#
        ),
    );
    peer.join().unwrap();
    assert_eq!(strings(&lua, "got"), ["after the ping"]);
}

/// A connection the peer resets is reported to `onerror`, then `onclose(1006)`.
#[test]
fn a_reset_connection_is_an_error_then_a_close() {
    let lua = lua();
    let (port, peer) = resetting_peer(&lua);
    run(
        &lua,
        &format!(
            r#"
            log = {{}}
            local ws = client.websocket("ws://127.0.0.1:{port}", {{
                onerror = function() table.insert(log, "error") end,
                onclose = function(code, reason) table.insert(log, `close {{code}}`) end,
            }})
            go()
            while #log < 2 do pass() end
            "#
        ),
    );
    peer.join().unwrap();
    assert_eq!(strings(&lua, "log"), ["error", "close 1006"]);
}

/// A send that fails after the script closed the connection ends it quietly: `onclose(1000)` came with the close.
#[test]
fn a_send_the_peer_resets_fails_without_a_second_close() {
    let lua = lua();
    let (port, peer) = resetting_peer(&lua);
    run(
        &lua,
        &format!(
            r#"
            log = {{}}
            local ws = client.websocket("ws://127.0.0.1:{port}", {{
                onerror = function() table.insert(log, "error") end,
                onclose = function(code, reason) table.insert(log, `close {{code}}`) end,
            }})
            ws:send(string.rep("x", 64 * 1024 * 1024))
            ws:close()
            go()
            "#
        ),
    );
    peer.join().unwrap();
    assert_eq!(strings(&lua, "log"), ["close 1000"]);
}

/// A wire whose writes fail (the connection broke under a message being written) and whose reads wait.
struct WriteFails;

impl futures_util::Stream for WriteFails {
    type Item = Result<Message, tokio_tungstenite::tungstenite::Error>;
    fn poll_next(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        std::task::Poll::Pending
    }
}

impl futures_util::Sink<Message> for WriteFails {
    type Error = tokio_tungstenite::tungstenite::Error;
    fn poll_ready(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        std::task::Poll::Ready(Ok(()))
    }
    fn start_send(self: std::pin::Pin<&mut Self>, _: Message) -> Result<(), Self::Error> {
        Ok(())
    }
    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        std::task::Poll::Ready(Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe).into()))
    }
    fn poll_close(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        std::task::Poll::Ready(Ok(()))
    }
}

/// A connection made by hand, whose `onerror` and `onclose` record what they were told in the global `log`: the Luau
/// functions `fails()` (a connection whose task has one message to write to a wire that fails) and `racing()` (a peer's
/// close that ended the task before the script's own `close` queued its event).
fn wired(lua: &mlua::Lua) {
    fn connection(lua: &mlua::Lua) -> mlua::Result<Arc<Connection>> {
        let record: Function = lua
            .load("log = {} return function(event) return function(a) table.insert(log, event .. ' ' .. tostring(a)) end end")
            .eval()?;
        let onerror: Function = record.call("error")?;
        let onclose: Function = record.call("close")?;
        let dispatch: Function =
            lua.load(DISPATCH).call((None::<Function>, None::<Function>, onclose, onerror))?;
        let (hold, callbacks) = scheduler::hold(lua, dispatch)?;
        Ok(Arc::new(Connection {
            callbacks,
            hold: Mutex::new(Some(hold)),
            handlers: Handlers { open: false, message: false, error: true },
            closed: AtomicBool::new(false),
            close_scheduled: AtomicBool::new(false),
            close_ran: AtomicBool::new(false),
            transport_done: AtomicBool::new(false),
            close_by: watch::Sender::new(None),
        }))
    }
    let fails = lua
        .create_function(|lua, ()| {
            let connection = connection(lua)?;
            let (commands, receiver) = mpsc::unbounded_channel();
            let _ = commands.send(Command::Send(Message::text("x")));
            Life::of(lua).spawn(async move {
                transport(WriteFails, receiver, &connection).await;
                connection.transport_ended();
                drop(commands);
            });
            Ok(())
        })
        .unwrap();
    lua.globals().set("fails", fails).unwrap();
    let racing = lua
        .create_function(|lua, ()| {
            let connection = connection(lua)?;
            // the task has ended (and said so) while the script's `close` has not yet queued its event
            connection.transport_ended();
            lua.globals().set(
                "close_now",
                lua.create_function(move |_, ()| {
                    connection.finish(1000, Vec::new());
                    Ok(())
                })?,
            )?;
            Ok(())
        })
        .unwrap();
    lua.globals().set("racing", racing).unwrap();
}

/// A message that cannot be written to the wire is an error saying so (`websocket send failed: ...`, not a read's
/// error), then `onclose(1006)`.
#[test]
fn a_failing_write_is_a_send_error_then_a_close() {
    let lua = lua();
    wired(&lua);
    run(&lua, "fails() while #log < 2 do pass() end");
    let log = strings(&lua, "log");
    assert!(log[0].starts_with("error websocket send failed: "), "{log:?}");
    assert_eq!(log[1], "close 1006");
}

/// The task's end does not let the run go before the close event has run: a close queued after the task ended is still
/// delivered. (Without the check the run ended first and `onclose` never came.)
#[test]
fn the_end_of_the_task_waits_for_the_close_event() {
    let lua = lua();
    wired(&lua);
    run(
        &lua,
        "
        racing()
        for _ = 1, 20 do pass() end
        close_now()
        ",
    );
    assert_eq!(strings(&lua, "log"), ["close 1000"]);
}

/// A connection the script let go of (its handle collected) goes on delivering what the peer sends.
#[test]
fn a_connection_outlives_its_handle() {
    let (port, peer) = outside_peer(Peer::GreetsLater);
    let lua = lua();
    let collect = lua.create_function(|lua, ()| lua.gc_collect()).unwrap();
    lua.globals().set("collect", collect).unwrap();
    run(
        &lua,
        &format!(
            r#"
            got = {{}}
            local ws = client.websocket("ws://127.0.0.1:{port}", {{ onmessage = function(m) table.insert(got, m) end }})
            ws = nil
            collect()
            collect()
            while #got < 1 do pass() end
            "#
        ),
    );
    peer.join().unwrap();
    assert_eq!(strings(&lua, "got"), ["late greeting"]);
}

/// What the script sets is what is sent: an `Accept` of its own, a `Content-Type` of its own with a body, and no
/// header whose value is no string or number.
#[test]
fn the_scripts_headers_are_sent_and_what_is_no_header_is_not() {
    let lua = lua();
    run(
        &lua,
        r#"
        local seen
        local instance = server.serve({ port = 0, handler = function(req) seen = req return "" end })
        client.request(`127.0.0.1:{instance.port}/`, {
            body = "a,b",
            headers = { ["X-Skip"] = true, ["X-Keep"] = "1", Accept = "text/csv", ["Content-Type"] = "text/csv" },
        })
        results = {
            tostring(seen.headers["x-skip"]),
            seen.headers["x-keep"],
            seen.headers.accept,
            seen.headers["content-type"],
        }
        instance.close()
        "#,
    );
    assert_eq!(strings(&lua, "results"), ["nil", "1", "text/csv", "text/csv"]);
}

/// A connection with no callbacks at all still ends as the peer ends it, and a second close is nothing.
#[test]
fn a_connection_without_callbacks_ends_quietly() {
    let lua = lua();
    run(
        &lua,
        r#"
        local ended = false
        local instance = server.serve({
            port = 0,
            handler = function(req, current) current:upgrade(req) return nil end,
            websocket = {
                message = function(ws) ws:send("echo") ws:close() end,
                close = function() ended = true end,
            },
        })
        local ws = client.websocket(`ws://127.0.0.1:{instance.port}/`)
        ws:send("a")
        while not ended do pass() end
        ws:close()
        ws:close()
        instance.close()
        "#,
    );
    let (port, peer) = resetting_peer(&lua);
    run(&lua, &format!(r#"client.websocket("ws://127.0.0.1:{port}") go()"#));
    peer.join().unwrap();
}
