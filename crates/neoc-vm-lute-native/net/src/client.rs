//! `@lute/net/client`, as Lute's `client.cpp` and `client_websocket.cpp` build it (curl there, `neoc-net` here): a
//! read-only table of `request` and `websocket`.
//!
//! - `request(url, metadata?)` waits for the whole response and returns `{ body, headers, status, ok }`. As curl does
//!   for Lute: a URL without a scheme is `http://`, redirects are followed (up to curl's 30), `Accept: */*` is sent
//!   unless the script sends its own, and a body is sent as curl's `CURLOPT_POSTFIELDS` sends it (a `GET` with a body
//!   is a `POST`, `Content-Type: application/x-www-form-urlencoded` unless the script says otherwise). A method the
//!   script sets other than `GET` is sent on every hop, as curl's `CURLOPT_CUSTOMREQUEST` is: a `303` (or a `301` or
//!   `302`) drops the body but keeps an explicit `PUT`; a `307` or `308` keeps both. There are no time limits but
//!   curl's 300 s to connect. A failure is raised as `network request failed: <why>`.
//! - **Proxies** are read from the environment as curl reads them, for each hop: `http_proxy` (lower case only),
//!   `https_proxy` / `HTTPS_PROXY`, then `all_proxy` / `ALL_PROXY`; `no_proxy` / `NO_PROXY` lists the hosts that go
//!   direct (`*` alone, names that cover their subdomains, addresses, `address/bits` ranges). They are read as
//!   `@lute/process.env` leaves the environment, as curl sees Lute's `setenv`. A proxy is `http://`, its port 1080
//!   unless given, its `user:password` sent as `Proxy-Authorization: Basic` (never shown in an error, which names
//!   the variable); `https://` goes through a `CONNECT` tunnel. A WebSocket reads `ws_proxy` / `wss_proxy` (and
//!   `all_proxy`) the same way and always tunnels.
//! - `websocket(url, options?)` waits until the connection is open, then returns its handle (`send`, `close`) and
//!   calls `onopen` on a thread of its own, queued before anything the server sends; each message (a string for
//!   text, a buffer for binary) goes to `onmessage`, the end to `onclose(code, reason)` and a failure to
//!   `onerror(message)` then `onclose(1006, "")`. A `Sec-WebSocket-Protocol` among `headers` is offered in the
//!   upgrade. `close` sends an empty close frame and calls `onclose(1000, "")` at once, as Lute does. The connection
//!   keeps the run alive, even once the script has let go of its handle, until it closes and, after `close`, until
//!   what was queued and its close frame are sent, for at most 5 s: a peer that stops reading has its connection
//!   dropped then.
//!
//! Known differences from Lute: response header names are lower case (curl keeps the server's case) and are those of
//! the last response of a redirect chain (curl's `curl_easy_nextheader(…, 0, …)` gives the first's), several
//! `set-cookie` headers are joined with a line feed where curl joins every header with `", "`, and the reason of a
//! failure is `neoc-net`'s wording, not curl's. TLS is rustls checked against the platform's trust store, as curl's
//! `CURLSSLOPT_NATIVE_CA` checks it. A hop to another origin drops `Authorization`, `Cookie`, `Proxy-Authorization`,
//! `Origin` and `Host` (curl drops the first two). Only `http://` proxies are built (curl also takes `https://` and
//! SOCKS proxies, which are refused here). A WebSocket that offers a subprotocol fails when the server answers with
//! none, or with one it did not offer (curl does not check). A closed WebSocket gets 5 s to send what was queued and
//! its close frame; Lute's keep-alive waits as long as the peer takes.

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
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::Message;

use crate::{Payload, Received, check_string, fail, string_of, type_error};

/// curl's default `CURLOPT_CONNECTTIMEOUT`: 300 s.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(300);
/// curl's default `CURLOPT_MAXREDIRS` (since curl 8.3).
const MAX_REDIRECTS: u32 = 30;
/// curl has no limit on a quiet connection; `neoc-net` needs one, so it is a year.
const IDLE_TIMEOUT: f64 = 365.0 * 24.0 * 3600.0;
/// How long a WebSocket the script (or the peer) closed may take to send what was queued and its close frame: a peer
/// that stops reading would otherwise hold the run forever. After it, the connection is dropped.
#[cfg(not(test))]
pub(crate) const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);
#[cfg(test)]
pub(crate) const CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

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
    // `CURLOPT_POSTFIELDS`: with a body, curl's form content type unless the script sends its own
    let form_type = !body.is_empty() && !has("content-type");
    sent.extend(headers);
    let plan = Plan {
        // `CURLOPT_CUSTOMREQUEST` for any method but `GET`: sent on every hop
        explicit: (method != "GET").then_some(method),
        body: (!body.is_empty()).then(|| bytes::Bytes::from(body)),
        body_dropped: false,
        headers: sent,
        form_type,
        proxies: ProxyVariables::of(lua),
    };
    let spawn = spawner(lua);
    Ok(async move {
        let failed = |error: NetError| LuteError::Plain(format!("network request failed: {error}"));
        let response = plan.send(url, &spawn).await.map_err(failed)?;
        let status = response.status;
        let headers = response.headers;
        let body = response.body.read_all(u64::MAX).await.map_err(failed)?;
        Ok(Response { body, headers, status })
    })
}

/// A request as curl makes it for Lute, hop by hop: Lute sets `CURLOPT_FOLLOWLOCATION`, `CURLOPT_CUSTOMREQUEST` for a
/// method other than `GET`, and `CURLOPT_POSTFIELDS` for a body.
struct Plan {
    /// The method the script set, when it is not `GET`: curl sends it on every hop, whatever a redirect does to the
    /// body.
    explicit: Option<String>,
    /// The body, while the hops still carry it.
    body: Option<bytes::Bytes>,
    /// A redirect dropped the body: a `Content-Length` the script set no longer describes what is sent.
    body_dropped: bool,
    /// The script's headers (and `Accept`), as given.
    headers: BTreeMap<String, String>,
    /// Send curl's `application/x-www-form-urlencoded` with the body.
    form_type: bool,
    proxies: ProxyVariables,
}

impl Plan {
    /// The response the chain of redirects ends at. Each hop is one request without redirects; between hops, as curl
    /// does: a `301`, `302` or `303` drops the body (curl turns its POST into a GET), a `307` or `308` keeps it; the
    /// method on the wire is the script's own on every hop, or `POST` while there is a body and `GET` after; a hop to
    /// another origin loses `Authorization`, `Cookie`, `Proxy-Authorization`, `Origin` and `Host`. Each hop goes through
    /// the proxy the environment names for its URL.
    async fn send(mut self, url: String, spawn: &neoc_net::Spawner) -> Result<neoc_net::Response, NetError> {
        let mut url = url::Url::parse(&url).map_err(|e| NetError::InvalidUrl { reason: e.to_string() })?;
        let mut followed = 0;
        loop {
            let response = self.hop(&url, spawn).await?;
            // the first `Location` field as sent, as curl keeps the first: `headers` joins several into one value
            let Some(location) =
                response.location.as_ref().filter(|_| matches!(response.status, 301 | 302 | 303 | 307 | 308))
            else {
                return Ok(response);
            };
            if followed >= MAX_REDIRECTS {
                return Err(NetError::TooManyRedirects { max_redirects: MAX_REDIRECTS });
            }
            followed += 1;
            let location = std::str::from_utf8(location).map_err(|_| NetError::InvalidUrl {
                reason: format!("the {} response's Location is not valid UTF-8", response.status),
            })?;
            let next = url.join(location).map_err(|e| NetError::InvalidUrl {
                reason: format!("the {} response's Location is not a valid URL: {e}", response.status),
            })?;
            if !matches!(next.scheme(), "http" | "https") {
                return Err(NetError::InvalidUrl {
                    reason: format!(
                        "the {} response's Location is a {}: URL; only http:// and https:// redirects are followed",
                        response.status,
                        next.scheme()
                    ),
                });
            }
            if matches!(response.status, 301..=303) && self.body.take().is_some() {
                self.body_dropped = true;
            }
            let same_origin = url.scheme() == next.scheme()
                && url.host_str() == next.host_str()
                && url.port_or_known_default() == next.port_or_known_default();
            if !same_origin {
                for name in ["authorization", "cookie", "proxy-authorization", "origin", "host"] {
                    self.headers.retain(|given, _| !given.eq_ignore_ascii_case(name));
                }
            }
            url = next;
            // `response` drops here: the redirect's body is never read
        }
    }

    /// One request to `url`, redirects not followed.
    async fn hop(&self, url: &url::Url, spawn: &neoc_net::Spawner) -> Result<neoc_net::Response, NetError> {
        let method = match (&self.explicit, &self.body) {
            (Some(method), _) => method.clone(),
            (None, Some(_)) => "POST".to_owned(),
            (None, None) => "GET".to_owned(),
        };
        let mut headers = self.headers.clone();
        let body = if let Some(body) = &self.body {
            if self.form_type {
                headers.insert("Content-Type".to_owned(), "application/x-www-form-urlencoded".to_owned());
            }
            RequestBody::Full(body.clone())
        } else {
            // a length the script set no longer describes a body a redirect dropped; on a request that never had
            // one it stays, and `Prepared` checks it (`0` is sent, any other length refused)
            if self.body_dropped {
                headers.retain(|name, _| !name.eq_ignore_ascii_case("content-length"));
            }
            RequestBody::Empty
        };
        let options = ClientOptions {
            headers,
            ca_pem: None,
            connect_timeout: CONNECT_TIMEOUT.as_secs_f64(),
            idle_timeout: IDLE_TIMEOUT,
            timeout: None,
            follow_redirects: false,
            max_redirects: MAX_REDIRECTS,
            max_body: u64::MAX,
        };
        let proxy = self.proxies.proxy_for(url)?;
        let direct = proxy.is_none();
        let prepared = Prepared::new(&method, url.to_string(), body, &options)?.through(proxy);
        let started = std::time::Instant::now();
        match neoc_net::send(prepared, spawn).await {
            Err(NetError::Connect { reason }) if direct => {
                Err(NetError::Connect { reason: curl_connect_error(url, &reason, started.elapsed()) })
            }
            other => other,
        }
    }
}

/// What curl's error buffer says when no connection could be made to `url` (Lute's message after `network request
/// failed: `): `Could not resolve host: <host>` for a name that did not resolve, and otherwise `Failed to connect to
/// <host> port <port> after <n> ms: Could not connect to server`, the time being how long the attempt took. `reason` is
/// the transport's own words, which tell the two apart.
fn curl_connect_error(url: &url::Url, reason: &str, took: std::time::Duration) -> String {
    let host = url.host_str().unwrap_or_default();
    // curl names an IPv6 address without its brackets
    let host = host.strip_prefix('[').and_then(|host| host.strip_suffix(']')).unwrap_or(host);
    if reason.starts_with("dns error") {
        return format!("Could not resolve host: {host}");
    }
    let port = url.port_or_known_default().unwrap_or_default();
    format!(
        "Failed to connect to {host} port {port} after {} ms: Could not connect to server",
        took.as_millis()
    )
}

// ---- Proxies ----

/// The proxy variables curl reads, as the engine sees them: the process's environment as `@lute/process.env` leaves
/// it (curl sees Lute's `setenv`), unless the embedder gave the engine its own ([`set_proxy_variables`]).
#[derive(Clone, Default)]
struct ProxyVariables(Option<Arc<BTreeMap<String, String>>>);

/// The variables an engine's `@lute/net/client` reads its proxies from (`http_proxy`, `https_proxy`, `all_proxy`,
/// `no_proxy` and the upper-case forms curl reads), in place of the process's environment: for an embedder that
/// carries its own environment, and for tests.
pub fn set_proxy_variables(lua: &Lua, variables: BTreeMap<String, String>) {
    lua.set_app_data(ProxyVariables(Some(Arc::new(variables))));
}

impl ProxyVariables {
    fn of(lua: &Lua) -> Self {
        lua.app_data_ref::<Self>().map_or_default(|variables| variables.clone())
    }

    /// A variable, unset when empty.
    fn get(&self, name: &str) -> Option<String> {
        let value = match &self.0 {
            Some(variables) => variables.get(name).cloned(),
            None => {
                neoc_vm_lute_process::env_var(name).map(|value| String::from_utf8_lossy(&value).into_owned())
            }
        };
        value.filter(|value| !value.trim().is_empty())
    }

    /// The proxy curl would use for `url`: none when `no_proxy` (or `NO_PROXY`) covers its host; otherwise
    /// `<scheme>_proxy` (lower case, then upper case, except `HTTP_PROXY`, which curl never reads), then `all_proxy`
    /// (`ALL_PROXY`). A proxy address that is not valid is an error naming the variable, never its value (which may
    /// hold a password).
    fn proxy_for(&self, url: &url::Url) -> Result<Option<neoc_net::Proxy>, NetError> {
        let Some(host) = url.host() else { return Ok(None) };
        let no_proxy = self.get("no_proxy").or_else(|| self.get("NO_PROXY"));
        if no_proxy.is_some_and(|list| no_proxy_covers(&list, &host)) {
            return Ok(None);
        }
        let scheme = url.scheme().to_ascii_lowercase();
        let lower = format!("{scheme}_proxy");
        let upper = lower.to_ascii_uppercase();
        let mut names = vec![lower.as_str()];
        if scheme != "http" {
            names.push(upper.as_str());
        }
        names.extend(["all_proxy", "ALL_PROXY"]);
        let Some((name, spec)) = names.into_iter().find_map(|name| self.get(name).map(|spec| (name, spec)))
        else {
            return Ok(None);
        };
        neoc_net::Proxy::parse(&spec)
            .map(Some)
            .map_err(|error| NetError::InvalidInput { reason: format!("the proxy in `{name}`: {error}") })
    }
}

/// Whether curl's `no_proxy` list (names and addresses, separated by commas or spaces) covers `host`: a list that is
/// `*` alone covers every host (a `*` among other entries matches nothing, as in curl); a name covers itself and its
/// subdomains (a leading `.` is ignored, case is not); an address covers itself, or an address range when written
/// `address/bits`.
fn no_proxy_covers(list: &str, host: &url::Host<&str>) -> bool {
    if list == "*" {
        return true;
    }
    let address: Option<std::net::IpAddr> = match host {
        url::Host::Ipv4(ip) => Some((*ip).into()),
        url::Host::Ipv6(ip) => Some((*ip).into()),
        url::Host::Domain(_) => None,
    };
    let name = match host {
        url::Host::Domain(name) => name.trim_end_matches('.').to_ascii_lowercase(),
        _ => String::new(),
    };
    list.split([',', ' ', '\t']).map(str::trim).filter(|entry| !entry.is_empty()).any(|entry| {
        if let Some(address) = address {
            let entry = entry.trim_start_matches('[').trim_end_matches(']');
            return match entry.split_once('/') {
                Some((network, bits)) => in_range(address, network, bits),
                None => entry.parse::<std::net::IpAddr>().is_ok_and(|given| given == address),
            };
        }
        let entry = entry.trim_start_matches('.').trim_end_matches('.').to_ascii_lowercase();
        name == entry || name.strip_suffix(&entry).is_some_and(|rest| rest.ends_with('.'))
    })
}

/// Whether `address` is in the range `network/bits`.
fn in_range(address: std::net::IpAddr, network: &str, bits: &str) -> bool {
    let (Ok(network), Ok(bits)) =
        (network.trim_end_matches(']').parse::<std::net::IpAddr>(), bits.parse::<u32>())
    else {
        return false;
    };
    match (address, network) {
        (std::net::IpAddr::V4(address), std::net::IpAddr::V4(network)) if bits <= 32 => {
            let mask = u32::MAX.checked_shl(32 - bits).unwrap_or(0);
            u32::from(address) & mask == u32::from(network) & mask
        }
        (std::net::IpAddr::V6(address), std::net::IpAddr::V6(network)) if bits <= 128 => {
            let mask = u128::MAX.checked_shl(128 - bits).unwrap_or(0);
            u128::from(address) & mask == u128::from(network) & mask
        }
        _ => false,
    }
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
    elseif event == "done" then
        return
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
    /// The close event has run (on the VM's thread).
    close_ran: AtomicBool,
    /// The connection's task has ended: a close frame the script asked for has been sent (or could not be).
    transport_done: AtomicBool,
    /// When the script closed the connection, the time by which the task must have sent what was queued and the
    /// close frame; it drops the connection then, even in the middle of a write a stalled peer never reads.
    close_by: watch::Sender<Option<tokio::time::Instant>>,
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
            // the run is let go only once the connection's task is done too, so that a script whose last act is
            // `ws:close()` ends after its close frame is sent, as Lute's keep-alive waits for it
            this.close_ran.store(true, Ordering::SeqCst);
            if this.transport_done.load(Ordering::SeqCst) {
                this.release();
            }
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

    /// The connection's task has ended: let the run go if the close event has run, on the VM's thread (an event that
    /// calls nothing of the script's).
    fn transport_ended(self: &Arc<Self>) {
        self.transport_done.store(true, Ordering::SeqCst);
        let this = self.clone();
        self.event(move |lua| {
            if this.close_ran.load(Ordering::SeqCst) {
                this.release();
            }
            Ok(MultiValue::from_iter([Value::String(lua.create_string("done")?)]))
        });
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
        handle.connection.close_by.send_replace(Some(tokio::time::Instant::now() + CLOSE_TIMEOUT));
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
        close_ran: AtomicBool::new(false),
        transport_done: AtomicBool::new(false),
        close_by: watch::Sender::new(None),
    });
    // curl sends a `Sec-WebSocket-Protocol` the script sets as it is; `neoc-net` makes that header from the offers
    let (offers, headers): (Vec<_>, Vec<_>) =
        headers.into_iter().partition(|(name, _)| name.eq_ignore_ascii_case("sec-websocket-protocol"));
    let protocols = offers
        .iter()
        .flat_map(|(_, value)| value.split(','))
        .map(str::trim)
        .filter(|protocol| !protocol.is_empty())
        .map(str::to_owned)
        .collect();
    let options = websocket::Options {
        headers: headers.into_iter().collect(),
        protocols,
        connect_timeout: CONNECT_TIMEOUT,
        ..websocket::Options::default()
    };
    let proxies = ProxyVariables::of(lua);
    let life = Life::of(lua);
    Ok(async move {
        let attempt = async {
            let parsed =
                url::Url::parse(&url).map_err(|e| NetError::InvalidUrl { reason: format!("{url}: {e}") })?;
            let proxy = proxies.proxy_for(&parsed)?;
            websocket::connect_via(&url, &options, proxy.as_ref()).await
        };
        let connected = match attempt.await {
            Ok(connected) => connected,
            Err(error) => {
                connection.release();
                return Err(LuteError::Plain(format!("websocket connect failed: {error}")));
            }
        };
        let (commands, receiver) = mpsc::unbounded_channel();
        // `onopen` is queued before anything the peer sends can be: the reader starts after
        connection.opened();
        life.spawn(run(connected.socket, receiver, connection.clone()));
        Ok(Handle { commands, connection })
    })
}

/// A connection's task: what the handle sends goes out, what the peer sends comes in as events. When it ends, the
/// connection may let the run go.
async fn run(socket: Socket, commands: mpsc::UnboundedReceiver<Command>, connection: Arc<Connection>) {
    transport(socket, commands, &connection).await;
    connection.transport_ended();
}

async fn transport(
    mut socket: Socket,
    mut commands: mpsc::UnboundedReceiver<Command>,
    connection: &Arc<Connection>,
) {
    // the handle may be collected while the connection is open: its commands end, the connection goes on
    let mut listening = true;
    let mut close_by = connection.close_by.subscribe();
    loop {
        tokio::select! {
            command = commands.recv(), if listening => match command {
                Some(Command::Send(message)) => {
                    let sent = tokio::select! {
                        sent = socket.send(message) => sent,
                        // closed, and the peer has not taken what was queued in time: dropped
                        () = passed(&mut close_by) => return,
                    };
                    if let Err(error) = sent {
                        connection.failed(format!("websocket send failed: {error}"));
                        return;
                    }
                }
                Some(Command::Close) => {
                    tokio::select! {
                        _ = socket.send(Message::Close(None)) => {}
                        () = passed(&mut close_by) => {}
                    }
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
                    // the answering close frame, as long as a peer that stopped reading allows
                    let _ = tokio::time::timeout(CLOSE_TIMEOUT, socket.close(None)).await;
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

/// Once the script has closed the connection and its time to finish (`close_by`) has passed; never before.
async fn passed(close_by: &mut watch::Receiver<Option<tokio::time::Instant>>) {
    let at = match close_by.wait_for(Option::is_some).await {
        Ok(at) => *at,
        // the connection is gone, and with it any close
        Err(_) => None,
    };
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables(pairs: &[(&str, &str)]) -> ProxyVariables {
        ProxyVariables(Some(Arc::new(
            pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
        )))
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
        assert!(covers("a.invalid example.com", "http://example.com/"));
        assert!(covers("127.0.0.1", "http://127.0.0.1:8080/"));
        assert!(!covers("127.0.0.1", "http://127.0.0.2/"));
        assert!(covers("10.0.0.0/8", "http://10.1.2.3/"));
        assert!(!covers("10.0.0.0/8", "http://11.1.2.3/"));
        assert!(covers("::1", "http://[::1]/"));
        assert!(covers("[fd00::]/8", "http://[fd12::1]/"));
        assert!(!covers("example.com", "http://127.0.0.1/"));
        let env = variables(&[("http_proxy", "h:1"), ("NO_PROXY", "skip.example")]);
        assert_eq!(chosen(&env, "http://a.skip.example/"), None);
        assert!(chosen(&env, "http://other.example/").is_some());
    }
}
