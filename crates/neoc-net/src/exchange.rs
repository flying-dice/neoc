//! One request, from the first connection to the last byte of the body: connect, send, follow redirects, read the
//! body. The rules each step follows are in the module docs of `redirect` and `idle`; the limits
//! (`options::Limits`) apply as follows.
//!
//! - `connect_timeout` bounds each connection: the name lookup, the TCP connect and the TLS handshake. The TCP part is
//!   hyper-util's `HttpConnector`, which races the addresses a name resolves to (Happy Eyeballs, RFC 8305), so a host
//!   whose IPv6 address does not answer is reached over IPv4 instead of using up the whole timeout on the first address.
//! - `idle_timeout` is measured on each socket (see `idle`).
//! - `timeout`, when given, bounds the request as a whole: every hop, and every read of the body until its end.
//! - `max_body` bounds a body read whole ([`Body::read_all`]). A body read chunk by chunk ([`Body::chunk`]) has no
//!   cap: the reader decides how much it keeps. The bodies of redirect responses are not read: the connection is
//!   dropped, so a hop cannot make the client buffer anything.
//!
//! The module never decodes `Content-Encoding` and sends no `Accept-Encoding`: the body is the bytes on the wire,
//! so the cap is a cap on what is read from the socket and a small response cannot expand past it.

use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full, StreamBody};
use hyper::body::{Body as _, Frame, Incoming};
use hyper::header::{HOST, HeaderMap, HeaderValue, LOCATION};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioIo;
use parking_lot::Mutex;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use tokio::time::Instant;
use tokio_rustls::rustls::pki_types::ServerName;
use tracing::Instrument as _;
use url::{Position, Url};

use crate::Spawner;
use crate::error::{NetError, TimeLimit, chain};
use crate::idle::{Fired, IdleIo};
use crate::options::{Limits, Prepared, RequestBody};
use crate::proxy::Proxy;
use crate::redirect;
use crate::tls::Tls;

/// The body a request is sent with: hyper's, boxed, whatever it was made from.
type SendBody = BoxBody<Bytes, std::io::Error>;

/// A response: the last one of the redirect chain, its body not read yet.
pub struct Response {
    /// The status code.
    pub status: u16,
    /// The headers, one entry per name (see [`crate::collect_headers`]).
    pub headers: Vec<(String, String)>,
    /// The first `Location` field, as the server sent it: for a caller that follows redirects itself (`headers`
    /// joins several fields of one name into one value).
    pub location: Option<Vec<u8>>,
    /// The URL the response came from: the last one of the chain.
    pub url: String,
    /// At least one redirect was followed.
    pub redirected: bool,
    /// The body, read as it arrives.
    pub body: Body,
}

/// Idle HTTP/1 connections belonging to one caller, normally one Lua VM.
#[derive(Clone, Default)]
pub struct HttpPool(Arc<Mutex<Vec<IdleConnection>>>);

#[derive(PartialEq)]
struct PoolKey {
    origin: Box<str>,
    idle_timeout: Duration,
}

struct IdleConnection {
    key: PoolKey,
    conn: Connection,
    returned: Instant,
}

impl HttpPool {
    pub async fn send(&self, prepared: Prepared, spawn: &Spawner) -> Result<Response, NetError> {
        send_inner(prepared, spawn, Some(self)).await
    }

    fn take(&self, key: &PoolKey) -> Option<Connection> {
        let mut idle = self.0.lock();
        idle.retain(|item| {
            !item.conn.sender.is_closed() && item.returned.elapsed() < Duration::from_secs(30)
        });
        let index = idle.iter().rposition(|item| &item.key == key)?;
        Some(idle.swap_remove(index).conn)
    }

    fn put(&self, key: PoolKey, conn: Connection) {
        let mut idle = self.0.lock();
        if idle.len() < 32 && !conn.sender.is_closed() {
            idle.push(IdleConnection { key, conn, returned: Instant::now() });
        }
    }
}

/// A cancellation handle for this response alone, including after its socket is reused.
#[derive(Clone)]
pub struct BodyCloser(Arc<Mutex<Option<AbortHandle>>>);

impl BodyCloser {
    pub fn abort(&self) {
        if let Some(driver) = self.0.lock().take() {
            driver.abort();
        }
    }
}

/// Perform the request `prepared` describes, up to the head of the response the chain ends at. The body is read
/// with [`Body::chunk`] or [`Body::read_all`]; the whole-request `timeout` goes on applying to those reads. The
/// connections it opens are spawned with `spawn`: a spawner that aborts them (an engine shutting down) closes them.
pub async fn send(prepared: Prepared, spawn: &Spawner) -> Result<Response, NetError> {
    send_inner(prepared, spawn, None).await
}

#[tracing::instrument(target = "neoc_perf", level = "trace", name = "http.fetch", skip_all,
    fields(otel.status_code = tracing::field::Empty))]
async fn send_inner(
    prepared: Prepared,
    spawn: &Spawner,
    pool: Option<&HttpPool>,
) -> Result<Response, NetError> {
    let total = prepared.limits.total;
    let deadline = total.map(|limit| (Instant::now() + limit, limit));
    let work = head(prepared, spawn, pool);
    let head = match deadline {
        None => work.await,
        // dropping `work` drops its connection, which stops the driver
        Some((at, limit)) => tokio::time::timeout_at(at, work).await.unwrap_or_else(|_| Err(whole(limit))),
    };
    let Head { resp, conn, reuse, url, redirected } = head.inspect_err(|_| {
        tracing::Span::current().record("otel.status_code", "ERROR");
    })?;
    let closer = BodyCloser(Arc::new(Mutex::new(Some(conn.driver.clone()))));
    let status = resp.status().as_u16();
    let headers = crate::collect_headers(resp.headers());
    let location = resp.headers().get(LOCATION).map(|value| value.as_bytes().to_vec());
    Ok(Response {
        status,
        headers,
        location,
        url: url.to_string(),
        redirected,
        body: Body { incoming: resp.into_body(), conn: Some(conn), closer, reuse, deadline, done: false },
    })
}

fn whole(limit: Duration) -> NetError {
    NetError::timed_out(TimeLimit::Timeout, format!("the request took longer than {}s", secs(limit)))
}

/// A response body on its connection. Dropping a partially read body closes the connection.
pub struct Body {
    incoming: Incoming,
    conn: Option<Connection>,
    closer: BodyCloser,
    reuse: Option<(HttpPool, PoolKey)>,
    /// When the whole-request `timeout` passes, and how long it was.
    deadline: Option<(Instant, Duration)>,
    done: bool,
}

impl Body {
    /// What closes the body's connection from elsewhere (a reader that waits on [`Body::chunk`] ends then): the
    /// handle of the task that drives it.
    pub fn closer(&self) -> BodyCloser {
        self.closer.clone()
    }

    /// The length the response declares (`Content-Length`), when it declares one.
    fn declared_len(&self) -> Option<u64> {
        self.incoming.size_hint().exact()
    }

    /// The next piece of the body as it arrived; `None` at its end.
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, NetError> {
        if self.done {
            return Ok(None);
        }
        let Some(conn) = &self.conn else { return Ok(None) };
        let next = async {
            loop {
                match self.incoming.frame().await {
                    None => {
                        // hyper ends a body the same way whether it arrived in full or its connection's driver was
                        // aborted (the engine shut down): only the driver knows, and a cut body is never a whole one
                        conn.ended_early()?;
                        return Ok(None);
                    }
                    Some(Err(e)) => return Err(NetError::from_hyper(&e, conn.fired.after())),
                    Some(Ok(frame)) => {
                        if let Ok(data) = frame.into_data()
                            && !data.is_empty()
                        {
                            return Ok(Some(data));
                        }
                    }
                }
            }
        };
        let read = match self.deadline {
            None => next.await,
            Some((at, limit)) => {
                tokio::time::timeout_at(at, next).await.unwrap_or_else(|_| Err(whole(limit)))
            }
        };
        if !matches!(read, Ok(Some(_))) {
            self.done = true;
            // Disarm the scripted response before giving its socket to a new request.
            let may_reuse = self.closer.0.lock().take().is_some();
            if let Some(conn) = self.conn.take()
                && may_reuse
                && matches!(read, Ok(None))
                && let Some((pool, key)) = self.reuse.take()
            {
                pool.put(key, conn);
            }
        }
        read
    }

    /// The rest of the body, at most `max` bytes: a longer one is `too_large`, a declared length over the cap
    /// before a byte is read.
    #[tracing::instrument(target = "neoc_perf", level = "trace", name = "http.body", skip_all)]
    pub async fn read_all(mut self, max: u64) -> Result<Vec<u8>, NetError> {
        let too_large = || NetError::TooLarge { max_body: max };
        // a declared length is only a hint, so the cap is enforced on what actually arrives too (a chunked body has
        // no length)
        let declared = self.declared_len();
        if declared.is_some_and(|n| n > max) {
            return Err(too_large());
        }
        let mut buf = Vec::with_capacity(usize::try_from(declared.unwrap_or(0).min(1 << 20)).unwrap_or(0));
        while let Some(data) = self.chunk().await? {
            if (buf.len() as u64).saturating_add(data.len() as u64) > max {
                return Err(too_large());
            }
            buf.extend_from_slice(&data);
        }
        Ok(buf)
    }
}

/// The response the request ends at (the last of the redirect chain), its body not read yet, on its connection.
struct Head {
    resp: HyperResponse<Incoming>,
    conn: Connection,
    reuse: Option<(HttpPool, PoolKey)>,
    url: Url,
    redirected: bool,
}

/// The body of each hop: a whole body is sent again on a redirect that keeps it; a streamed one only once.
enum Sending {
    Empty,
    Full(Bytes),
    Stream(Option<mpsc::Receiver<Result<Bytes, std::io::Error>>>),
}

impl Sending {
    fn has_content(&self) -> bool {
        !matches!(self, Self::Empty)
    }

    /// The body of the next hop. A stream that was sent already is gone: `None`.
    fn next(&mut self) -> Option<(SendBody, bool)> {
        match self {
            Self::Empty => Some((Full::new(Bytes::new()).map_err(never).boxed(), true)),
            Self::Full(bytes) => Some((Full::new(bytes.clone()).map_err(never).boxed(), bytes.is_empty())),
            Self::Stream(rx) => {
                let rx = rx.take()?;
                let frames = futures_util::stream::unfold(rx, |mut rx| async move {
                    rx.recv().await.map(|chunk| (chunk.map(Frame::data), rx))
                });
                Some((BodyExt::boxed(StreamBody::new(frames)), false))
            }
        }
    }
}

fn never(e: Infallible) -> std::io::Error {
    match e {}
}

async fn head(prepared: Prepared, spawn: &Spawner, pool: Option<&HttpPool>) -> Result<Head, NetError> {
    let Prepared { mut method, url, mut headers, body, ca_pem, limits, proxy } = prepared;
    let mut url = Url::parse(&url).map_err(|e| NetError::invalid_url(e.to_string()))?;
    // a request through a proxy opens a connection of its own each time
    let pool = pool.filter(|_| ca_pem.is_none() && proxy.is_none());
    let mut tls = Tls::new(ca_pem);
    let mut body = match body {
        RequestBody::Empty => Sending::Empty,
        RequestBody::Full(bytes) => Sending::Full(bytes),
        RequestBody::Stream(rx) => Sending::Stream(Some(rx)),
    };
    let mut followed = 0_u32;
    loop {
        let target = Target::new(&url)?;
        let carries_content = body.has_content() || matches!(method.as_str(), "POST" | "PUT" | "PATCH");
        let (sent, empty) = body.next().ok_or_else(|| NetError::Other {
            reason: "the redirect asks for the body again, and a streamed body is sent only once".to_owned(),
        })?;
        let reuse = pool.map(|pool| {
            (
                pool.clone(),
                PoolKey {
                    origin: url.origin().ascii_serialization().into_boxed_str(),
                    idle_timeout: limits.idle,
                },
            )
        });
        let mut request = build_request(&method, &target, &headers, sent, carries_content && empty)?;
        // plain HTTP through a proxy: the absolute URL as the target, and the proxy's credentials
        if let Some(proxy) = proxy.as_ref().filter(|_| !target.tls) {
            *request.uri_mut() = target
                .absolute_target()
                .parse::<hyper::Uri>()
                .map_err(|e: hyper::http::uri::InvalidUri| NetError::invalid_url(e.to_string()))?;
            if let Some(value) = proxy.authorization()
                && !request.headers().contains_key(hyper::header::PROXY_AUTHORIZATION)
            {
                request.headers_mut().insert(hyper::header::PROXY_AUTHORIZATION, value.clone());
            }
        }
        let idle = reuse.as_ref().and_then(|(pool, key)| pool.take(key));
        let (conn, resp) = exchange(idle, request, &target, &mut tls, &limits, spawn, proxy.as_ref()).await?;
        let status = resp.status().as_u16();
        if limits.redirects > 0
            && redirect::is_redirect(status)
            && let Some(location) = resp.headers().get(LOCATION)
        {
            if followed >= limits.redirects {
                return Err(NetError::TooManyRedirects { max_redirects: limits.redirects });
            }
            followed += 1;
            let next = next_url(&url, status, location)?;
            let (next_method, keeps_body) = redirect::rewrite_method(status, &method);
            redirect::strip_headers(&mut headers, keeps_body, redirect::same_origin(&url, &next));
            method = next_method;
            if !keeps_body {
                body = Sending::Empty;
            }
            url = next;
            // `resp` and `conn` drop here: the redirect's body is never read and its connection closes
            continue;
        }
        return Ok(Head { resp, conn, reuse, url, redirected: followed > 0 });
    }
}

async fn exchange(
    idle: Option<Connection>,
    mut request: HyperRequest<SendBody>,
    target: &Target<'_>,
    tls: &mut Tls,
    limits: &Limits,
    spawn: &Spawner,
    proxy: Option<&Proxy>,
) -> Result<(Connection, HyperResponse<Incoming>), NetError> {
    if let Some(mut conn) = idle
        && conn
            .sender
            .ready()
            .instrument(tracing::trace_span!(target: "neoc_perf", "http.pool.ready"))
            .await
            .is_ok()
    {
        let send = conn.sender.try_send_request(request);
        match send.instrument(tracing::trace_span!(target: "neoc_perf", "http.headers.reused")).await {
            Ok(resp) => return Ok((conn, resp)),
            Err(mut error) => {
                // Hyper returns the request only if it was never put on the wire.
                request = error
                    .take_message()
                    .ok_or_else(|| NetError::from_hyper(error.error(), conn.fired.after()))?;
            }
        }
    }
    let mut conn = Connection::open(target, tls, limits, spawn, proxy).await?;
    let resp =
        conn.send(request).instrument(tracing::trace_span!(target: "neoc_perf", "http.headers.new")).await?;
    Ok((conn, resp))
}

/// The URL a redirect's `Location` names, which must be an `http` or `https` URL.
fn next_url(current: &Url, status: u16, location: &HeaderValue) -> Result<Url, NetError> {
    let invalid = |why: String| NetError::invalid_url(format!("the {status} response's Location {why}"));
    // UTF-8, not only visible ASCII: servers do send non-ASCII paths, and the `url` crate percent-encodes them
    let location =
        std::str::from_utf8(location.as_bytes()).map_err(|_| invalid("is not valid UTF-8".to_owned()))?;
    let next =
        redirect::resolve(current, location).ok_or_else(|| invalid("is not a valid URL".to_owned()))?;
    match next.scheme() {
        "http" | "https" => Ok(next),
        other => Err(invalid(format!("is a {other}: URL; only http:// and https:// redirects are followed"))),
    }
}

/// The request to send: the method, the target in origin form, the caller's headers and a `Host` of ours when they
/// have none, and the body. `says_empty` adds `Content-Length: 0`.
fn build_request(
    method: &str,
    target: &Target<'_>,
    headers: &HeaderMap,
    body: SendBody,
    says_empty: bool,
) -> Result<HyperRequest<SendBody>, NetError> {
    // hyper writes `content-length` for a non-empty body of known length only, and sends a body of unknown length
    // chunked. A request that carries content (a body was given, or the method defines content: POST, PUT, PATCH)
    // says `0` when it is empty, as RFC 9110 section 8.6 asks: a strict server answers 411 without it. A length the
    // caller set is left alone (it was checked against the body).
    let mut req = HyperRequest::builder()
        .method(method)
        .uri(target.request_target())
        .body(body)
        .map_err(|e| NetError::invalid_input(e.to_string()))?;
    let out = req.headers_mut();
    // a caller-set Host replaces ours: one `Host` line, as HTTP/1.1 requires
    if !headers.contains_key(HOST) {
        let host =
            HeaderValue::from_str(&target.host_header()).map_err(|e| NetError::invalid_url(e.to_string()))?;
        out.insert(HOST, host);
    }
    for (name, value) in headers {
        out.append(name.clone(), value.clone());
    }
    if says_empty && !out.contains_key(hyper::header::CONTENT_LENGTH) {
        out.insert(hyper::header::CONTENT_LENGTH, HeaderValue::from_static("0"));
    }
    Ok(req)
}

/// A parsed request URL: `http://` or `https://`, with a host.
pub(crate) struct Target<'u> {
    url: &'u Url,
    /// The host without the brackets of an IPv6 literal: what to connect to and what the certificate names.
    pub(crate) host: &'u str,
    port: u16,
    tls: bool,
}

impl<'u> Target<'u> {
    pub(crate) fn new(url: &'u Url) -> Result<Self, NetError> {
        let (tls, default_port) = match url.scheme() {
            "http" => (false, 80),
            "https" => (true, 443),
            _ => {
                return Err(NetError::invalid_url("only http:// and https:// URLs are supported"));
            }
        };
        let host = url
            .host_str()
            .map(|h| h.trim_start_matches('[').trim_end_matches(']'))
            .filter(|h| !h.is_empty())
            .ok_or_else(|| NetError::invalid_url("URL has no host"))?;
        Ok(Self { url, host, port: url.port().unwrap_or(default_port), tls })
    }

    /// The path and query: the request target in origin form (the fragment is never sent).
    fn request_target(&self) -> &str {
        &self.url[Position::BeforePath..Position::AfterQuery]
    }

    /// The request target in absolute form, as a proxy takes it: the scheme, host, port, path and query. Never the
    /// URL's user and password (the origin form never sent them; a proxy would write them to its log) nor its
    /// fragment.
    fn absolute_target(&self) -> String {
        format!("{}://{}{}", self.url.scheme(), self.host_header(), self.request_target())
    }

    /// `host:port`, an IPv6 address in brackets: what a TCP connect, or a proxy's `CONNECT`, takes.
    pub(crate) fn authority(&self) -> String {
        match self.url.host() {
            Some(url::Host::Ipv6(ip)) => format!("[{ip}]:{}", self.port),
            _ => format!("{}:{}", self.host, self.port),
        }
    }

    /// The `Host` header: the host, and the port when it is not the scheme's own.
    fn host_header(&self) -> String {
        let host = self.url.host_str().unwrap_or(self.host);
        match self.url.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        }
    }
}

/// An open connection: the sender, and the driver task that moves its bytes, which stops when this is dropped.
struct Connection {
    sender: hyper::client::conn::http1::SendRequest<SendBody>,
    driver: AbortHandle,
    fired: Fired,
    /// Set when the driver ended without finishing (aborted with the engine's `Life`, or panicked), before the
    /// response body it was feeding learns of it.
    lost: Arc<AtomicBool>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.driver.abort();
    }
}

impl Connection {
    /// Connect to the target (over TLS for `https`) within `limits.connect` and complete the HTTP/1.1 handshake.
    async fn open(
        target: &Target<'_>,
        tls: &mut Tls,
        limits: &Limits,
        spawn: &Spawner,
        proxy: Option<&Proxy>,
    ) -> Result<Self, NetError> {
        let connector = if target.tls { Some(tls.connector()?) } else { None };
        let fired = Fired::new(limits.idle);
        let attempt = async {
            let stream = match proxy {
                None => {
                    tcp_connect(target)
                        .instrument(tracing::trace_span!(target: "neoc_perf", "http.dns_tcp"))
                        .await?
                }
                // to the proxy; through a tunnel it opens for TLS, straight to it for plain HTTP
                Some(proxy) => {
                    let mut stream = tcp_connect_to(proxy.authority().to_owned()).await?;
                    if target.tls {
                        crate::proxy::tunnel(&mut stream, proxy, &target.authority()).await?;
                    }
                    stream
                }
            };
            let io = IdleIo::new(stream, fired.clone());
            match connector {
                None => handshake(TokioIo::new(io), spawn, &fired).await,
                Some(connector) => {
                    let name = ServerName::try_from(target.host.to_owned())
                        .map_err(|e| NetError::invalid_url(format!("{e}")))?;
                    let handshake_tls = connector
                        .connect(name, io)
                        .instrument(tracing::trace_span!(target: "neoc_perf", "http.tls"));
                    let io = handshake_tls.await.map_err(|e| match fired.after() {
                        Some(idle) => NetError::idle(idle),
                        None => NetError::tls(chain(&e)),
                    })?;
                    handshake(TokioIo::new(io), spawn, &fired).await
                }
            }
        };
        tokio::time::timeout(limits.connect, attempt).await.unwrap_or_else(|_| {
            Err(NetError::timed_out(
                TimeLimit::ConnectTimeout,
                format!("connecting took longer than {}s", secs(limits.connect)),
            ))
        })
    }

    /// `connection_lost` when the driver ended without finishing: a body that "ended" then was cut off.
    fn ended_early(&self) -> Result<(), NetError> {
        if self.lost.load(Ordering::SeqCst) {
            return Err(NetError::connection_lost(
                "the connection was closed before the response body ended",
            ));
        }
        Ok(())
    }

    async fn send(&mut self, req: HyperRequest<SendBody>) -> Result<HyperResponse<Incoming>, NetError> {
        self.sender.send_request(req).await.map_err(|e| NetError::from_hyper(&e, self.fired.after()))
    }
}

/// The TCP connection to `target`, through hyper-util's `HttpConnector`: the name lookup, then the addresses raced
/// (the other address family 300 ms after the first). No timeout of its own: `connect_timeout` bounds the whole attempt.
pub(crate) async fn tcp_connect(target: &Target<'_>) -> Result<tokio::net::TcpStream, NetError> {
    tcp_connect_to(target.authority()).await
}

/// The TCP connection to `authority` (`host:port`, an IPv6 address in brackets), as [`tcp_connect`] makes it.
pub(crate) async fn tcp_connect_to(authority: String) -> Result<tokio::net::TcpStream, NetError> {
    use tower_service::Service as _;
    let mut connector = HttpConnector::new();
    // the scheme is ours to check (`Target::new`); the connector only connects
    connector.enforce_http(false);
    // requests are small and one-shot: no waiting to coalesce them
    connector.set_nodelay(true);
    let uri: hyper::Uri = format!("http://{authority}/")
        .parse()
        .map_err(|e: hyper::http::uri::InvalidUri| NetError::invalid_url(e.to_string()))?;
    std::future::poll_fn(|cx| connector.poll_ready(cx)).await.map_err(|e| NetError::connect(chain(&e)))?;
    let io = connector.call(uri).await.map_err(|e| NetError::connect(chain(&e)))?;
    Ok(io.into_inner())
}

async fn handshake<T>(io: TokioIo<T>, spawn: &Spawner, fired: &Fired) -> Result<Connection, NetError>
where
    T: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (sender, conn) = hyper::client::conn::http1::handshake(io)
        .await
        .map_err(|e| NetError::from_hyper(&e, fired.after()))?;
    // the driver is spawned by the caller's spawner (an engine registers it, so shutting the engine down closes the
    // connection); a panic in it ends this connection only
    let lost = Arc::new(AtomicBool::new(false));
    let panicked = Arc::clone(&lost);
    let driver = spawn(Box::pin(Driver {
        conn: Box::pin(async move {
            if let Err(message) = crate::caught(conn).await {
                panicked.store(true, Ordering::SeqCst);
                tracing::error!(target: "neoc_net", %message, "a connection's driver panicked");
            }
        }),
        finished: false,
        lost: Arc::clone(&lost),
    }));
    Ok(Connection { sender, driver, fired: fired.clone(), lost })
}

/// The task that drives a connection. Dropped before it finished (aborted), it sets `lost` first, and only then drops
/// the connection and with it the sender of the response body: whoever reads the body sees `lost` when the body
/// ends.
struct Driver<F> {
    conn: Pin<Box<F>>,
    finished: bool,
    lost: Arc<AtomicBool>,
}

impl<F: Future<Output = ()>> Future for Driver<F> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let done = self.conn.as_mut().poll(cx);
        if done.is_ready() {
            self.finished = true;
        }
        done
    }
}

impl<F> Drop for Driver<F> {
    fn drop(&mut self) {
        if !self.finished {
            self.lost.store(true, Ordering::SeqCst);
        }
        // `conn` (and the body's sender in it) drops after this
    }
}

fn secs(d: Duration) -> f64 {
    d.as_secs_f64()
}

#[cfg(test)]
mod reuse_tests {
    use super::*;
    use crate::{ClientOptions, Spawner};

    /// A spawner of plain tokio tasks: the test has nothing to register them with.
    fn tokio_spawner() -> Spawner {
        Arc::new(|future| tokio::spawn(future).abort_handle())
    }
    use std::sync::atomic::AtomicUsize;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    #[tokio::test]
    async fn completed_fetches_reuse_a_socket_and_old_responses_cannot_abort_it() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let accepts = Arc::new(AtomicUsize::new(0));
        let count = accepts.clone();
        let server = tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                count.fetch_add(1, Ordering::Relaxed);
                tokio::spawn(async move {
                    let mut conn = BufReader::new(socket);
                    let mut line = String::new();
                    loop {
                        line.clear();
                        if conn.read_line(&mut line).await.unwrap_or(0) == 0 {
                            break;
                        }
                        // Close after receiving the request line, before sending a response.
                        if line.starts_with("POST ") {
                            break;
                        }
                        if line == "\r\n"
                            && conn
                                .get_mut()
                                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                                .await
                                .is_err()
                        {
                            break;
                        }
                    }
                });
            }
        });
        let pool = HttpPool::default();
        let spawn = tokio_spawner();
        let request =
            || Prepared::new("GET", url.clone(), RequestBody::Empty, &ClientOptions::default()).unwrap();
        let first = pool.send(request(), &spawn).await.unwrap();
        let old = first.body.closer();
        assert_eq!(first.body.read_all(2).await.unwrap(), b"ok");
        let next = pool.send(request(), &spawn).await.unwrap();
        old.abort();
        assert_eq!(next.body.read_all(2).await.unwrap(), b"ok");
        assert_eq!(accepts.load(Ordering::Relaxed), 1);
        let unread = pool.send(request(), &spawn).await.unwrap();
        drop(unread);
        assert_eq!(pool.send(request(), &spawn).await.unwrap().body.read_all(2).await.unwrap(), b"ok");
        assert_eq!(accepts.load(Ordering::Relaxed), 2);
        let post = Prepared::new("POST", url, RequestBody::Empty, &ClientOptions::default()).unwrap();
        assert!(pool.send(post, &spawn).await.is_err());
        assert_eq!(accepts.load(Ordering::Relaxed), 2, "a sent POST must never be replayed");
        server.abort();
    }
}
