//! Going through an HTTP proxy, as curl does with an `http://` proxy (`CURLOPT_PROXY`): a plain `http://` request is
//! sent to the proxy with its absolute URL as the request target; anything else (`https://`, `ws://`, `wss://`) asks
//! the proxy for a tunnel with `CONNECT host:port` and talks to the server through it, TLS included.
//!
//! A request goes through a proxy only when its caller says so ([`Prepared::through`](crate::Prepared::through),
//! [`websocket::connect_via`](crate::websocket::connect_via)): nothing here reads the environment. A request with a
//! proxy opens a connection of its own every time (no pooling), and a redirect it follows goes through the same
//! proxy.

use hyper::header::HeaderValue;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use url::Url;

use crate::error::NetError;

/// The port curl gives a proxy whose address names none (`CURLOPT_PROXYPORT`'s default).
const DEFAULT_PORT: u16 = 1080;
/// The most bytes of the proxy's answer to `CONNECT` read before it is refused.
const MAX_ANSWER: usize = 16 * 1024;

/// An HTTP proxy: where it is, and the credentials of its address, if any (sent as `Proxy-Authorization: Basic`).
///
/// Its address may carry a password, so neither it nor the credentials are ever shown: errors name no part of the
/// address but the scheme, `Debug` shows only `host:port` and whether there are credentials, and the header is
/// marked sensitive (hyper's `Debug` of a request shows `Sensitive` for it).
#[derive(Clone)]
pub struct Proxy {
    /// `host:port`, an IPv6 address in brackets: what to connect to.
    authority: String,
    authorization: Option<HeaderValue>,
}

impl std::fmt::Debug for Proxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Proxy")
            .field("authority", &self.authority)
            .field("credentials", &self.authorization.is_some())
            .finish()
    }
}

impl Proxy {
    /// The proxy `spec` names, as curl reads a proxy address: `[http://][user[:password]@]host[:port]`, the port 1080
    /// when none is given. Only `http://` proxies are built.
    ///
    /// # Errors
    /// `invalid_input` when `spec` is not such an address. The message says why, never what the address is: it may
    /// hold a password.
    pub fn parse(spec: &str) -> Result<Self, NetError> {
        let spec = spec.trim();
        let with_scheme = if spec.contains("://") { spec.to_owned() } else { format!("http://{spec}") };
        // `url`'s parse errors are fixed phrases ("invalid port number"), never the input
        let url = Url::parse(&with_scheme)
            .map_err(|e| NetError::invalid_input(format!("the proxy address is not valid: {e}")))?;
        if url.scheme() != "http" {
            return Err(NetError::invalid_input(format!(
                "the proxy address names a {}:// proxy; only http:// proxies are supported",
                url.scheme()
            )));
        }
        let host = url
            .host_str()
            .filter(|host| !host.is_empty())
            .ok_or_else(|| NetError::invalid_input("the proxy address has no host"))?;
        // `Url` drops a port that is the scheme's own: an `http://host:80` it gives back without one
        let port = url.port().unwrap_or(if names_port(&with_scheme) { 80 } else { DEFAULT_PORT });
        let authority = format!("{host}:{port}");
        let authorization = if url.username().is_empty() && url.password().is_none() {
            None
        } else {
            let user = percent_decode(url.username());
            let password = percent_decode(url.password().unwrap_or(""));
            let mut credentials = user;
            credentials.push(b':');
            credentials.extend_from_slice(&password);
            let value = format!("Basic {}", base64(&credentials));
            let mut value = HeaderValue::from_str(&value)
                .map_err(|_| NetError::invalid_input("the proxy's credentials are not valid"))?;
            value.set_sensitive(true);
            Some(value)
        };
        Ok(Self { authority, authorization })
    }

    /// `host:port`, as the TCP connect takes it.
    pub(crate) fn authority(&self) -> &str {
        &self.authority
    }

    /// The `Proxy-Authorization` the proxy's address carries, if any.
    pub(crate) fn authorization(&self) -> Option<&HeaderValue> {
        self.authorization.as_ref()
    }
}

/// Ask the proxy on `stream` for a tunnel to `authority` (`host:port`): `CONNECT`, then its answer, which must be a
/// `2xx`. Nothing past the answer's head is read, so the stream is the tunnel when this returns.
pub(crate) async fn tunnel(stream: &mut TcpStream, proxy: &Proxy, authority: &str) -> Result<(), NetError> {
    let mut request = format!("CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n");
    if let Some(value) = proxy.authorization().and_then(|value| value.to_str().ok()) {
        request.push_str("Proxy-Authorization: ");
        request.push_str(value);
        request.push_str("\r\n");
    }
    request.push_str("\r\n");
    let lost = |e: std::io::Error| NetError::connect(format!("the proxy {}: {e}", proxy.authority));
    stream.write_all(request.as_bytes()).await.map_err(lost)?;
    // the head of the answer, a byte at a time so that nothing of the tunnel is read with it
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() >= MAX_ANSWER {
            return Err(NetError::connect(format!(
                "the proxy {}'s answer to CONNECT is too long",
                proxy.authority
            )));
        }
        let byte = stream.read_u8().await.map_err(lost)?;
        head.push(byte);
    }
    let status_line = head.split(|byte| *byte == b'\n').next().unwrap_or_default();
    let status_line = String::from_utf8_lossy(status_line).trim().to_owned();
    let status = status_line.split_whitespace().nth(1).and_then(|code| code.parse::<u16>().ok());
    match status {
        Some(code) if (200..300).contains(&code) => Ok(()),
        _ => Err(NetError::connect(format!(
            "the proxy {} refused the tunnel to {authority}: {status_line}",
            proxy.authority
        ))),
    }
}

/// Whether the address (`scheme://…`) writes a port after its host, as curl tells `host:80` from `host`.
fn names_port(with_scheme: &str) -> bool {
    let rest = with_scheme.split_once("://").map_or(with_scheme, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#', '\\']).next().unwrap_or_default();
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, host_port)| host_port);
    let after_host = match host_port.rfind(']') {
        Some(end) => host_port.get(end + 1..).unwrap_or_default(),
        None => host_port,
    };
    after_host.rsplit_once(':').is_some_and(|(_, port)| !port.is_empty())
}

/// `%XX` escapes decoded, as the user and password of a URL are written.
fn percent_decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |at: usize| bytes.get(at).and_then(|byte| char::from(*byte).to_digit(16));
        if bytes[i] == b'%'
            && let (Some(high), Some(low)) = (hex(i + 1), hex(i + 2))
        {
            out.push(u8::try_from(high * 16 + low).unwrap_or(b'?'));
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

/// Standard base64, with padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], chunk.get(1).copied().unwrap_or(0), chunk.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (index, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if index <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_read_as_curl_reads_one() {
        let proxy = Proxy::parse("proxy.example").unwrap();
        assert_eq!(proxy.authority(), "proxy.example:1080");
        assert!(proxy.authorization().is_none());
        assert_eq!(Proxy::parse("http://127.0.0.1:3128/").unwrap().authority(), "127.0.0.1:3128");
        assert_eq!(Proxy::parse("[::1]:8080").unwrap().authority(), "[::1]:8080");
        let with = Proxy::parse("http://al%40ice:p%3Ass@proxy.example:8080").unwrap();
        // base64("al@ice:p:ss")
        assert_eq!(with.authorization().unwrap(), "Basic YWxAaWNlOnA6c3M=");
        assert!(Proxy::parse("socks5://proxy.example").is_err());
        assert!(Proxy::parse("https://proxy.example").is_err());
        assert!(Proxy::parse("http://").is_err());
    }

    #[test]
    fn an_explicit_port_80_is_kept_and_only_a_missing_port_is_1080() {
        for (spec, authority) in [
            ("http://proxy.example:80", "proxy.example:80"),
            ("proxy.example:80", "proxy.example:80"),
            ("http://u:p@proxy.example:80/", "proxy.example:80"),
            ("[::1]:80", "[::1]:80"),
            ("http://proxy.example", "proxy.example:1080"),
            ("u:p@proxy.example", "proxy.example:1080"),
            ("proxy.example:", "proxy.example:1080"),
            ("[::1]", "[::1]:1080"),
        ] {
            assert_eq!(Proxy::parse(spec).unwrap().authority(), authority, "{spec}");
        }
    }

    /// The address may hold a password: no error, `Debug` or header `Debug` shows it, or the credential made of it.
    #[test]
    fn a_proxy_password_is_never_shown() {
        for spec in [
            "http://user:s3cr3t@proxy.example:99999",
            "socks5://user:s3cr3t@proxy.example:1080",
            "https://user:s3cr3t@proxy.example",
            "http://user:s3cr3t@",
            "http://user:s3cr3t@proxy example",
        ] {
            let error = Proxy::parse(spec).err().unwrap();
            let shown = format!("{error} {error:?}");
            assert!(!shown.contains("s3cr3t") && !shown.contains("user"), "{spec}: {shown}");
        }
        let proxy = Proxy::parse("http://user:s3cr3t@proxy.example:8080").unwrap();
        // base64("user:s3cr3t")
        let credential = "dXNlcjpzM2NyM3Q=";
        let authorization = proxy.authorization().unwrap();
        assert!(authorization.is_sensitive());
        for shown in [format!("{proxy:?}"), format!("{proxy:#?}"), format!("{authorization:?}")] {
            assert!(!shown.contains("s3cr3t") && !shown.contains(credential), "{shown}");
        }
        assert_eq!(format!("{proxy:?}"), r#"Proxy { authority: "proxy.example:8080", credentials: true }"#);
    }

    /// A loopback proxy: `CONNECT host:port` opens a tunnel (`200`, then bytes both ways); any other request is
    /// answered `200` with its request line and its `Proxy-Authorization` as the body. Gives its port and the request
    /// lines it saw.
    async fn proxy() -> (u16, std::sync::Arc<parking_lot::Mutex<Vec<String>>>) {
        use tokio::io::{AsyncBufReadExt as _, BufReader};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = std::sync::Arc::new(parking_lot::Mutex::new(Vec::new()));
        let log = seen.clone();
        tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                let log = log.clone();
                tokio::spawn(async move {
                    let mut reader = BufReader::new(socket);
                    let mut first = String::new();
                    reader.read_line(&mut first).await.unwrap();
                    let mut authorization = String::new();
                    loop {
                        let mut line = String::new();
                        reader.read_line(&mut line).await.unwrap();
                        if let Some(value) = line.strip_prefix("proxy-authorization: ") {
                            authorization = value.trim().to_owned();
                        }
                        if line == "\r\n" {
                            break;
                        }
                    }
                    let first = first.trim().to_owned();
                    log.lock().push(first.clone());
                    let mut socket = reader.into_inner();
                    if let Some(target) =
                        first.strip_prefix("CONNECT ").and_then(|rest| rest.split(' ').next())
                    {
                        let mut upstream = TcpStream::connect(target).await.unwrap();
                        socket.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await.unwrap();
                        let _ = tokio::io::copy_bidirectional(&mut socket, &mut upstream).await;
                    } else {
                        let body = format!("{first}|{authorization}");
                        let answer =
                            format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len());
                        socket.write_all(answer.as_bytes()).await.unwrap();
                    }
                });
            }
        });
        (port, seen)
    }

    #[tokio::test]
    async fn a_plain_request_goes_to_the_proxy_in_absolute_form() {
        let (port, _) = proxy().await;
        let spawn: crate::Spawner = std::sync::Arc::new(|future| tokio::spawn(future).abort_handle());
        let proxy = Proxy::parse(&format!("http://user:pw@127.0.0.1:{port}")).unwrap();
        // the destination's user and password stay out of the request line, where the proxy would log them
        let prepared = crate::Prepared::new(
            "GET",
            "http://ou:opw@origin.invalid:8080/path?q=1#fragment".to_owned(),
            crate::RequestBody::Empty,
            &crate::ClientOptions::default(),
        )
        .unwrap()
        .through(Some(proxy));
        let response = crate::send(prepared, &spawn).await.unwrap();
        let body = response.body.read_all(1024).await.unwrap();
        // base64("user:pw")
        assert_eq!(
            String::from_utf8_lossy(&body),
            "GET http://origin.invalid:8080/path?q=1 HTTP/1.1|Basic dXNlcjpwdw=="
        );
    }

    #[tokio::test]
    async fn a_websocket_goes_through_a_connect_tunnel() {
        use futures_util::{SinkExt as _, StreamExt as _};
        use tokio_tungstenite::tungstenite::Message;
        let (port, seen) = proxy().await;
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server_port = server.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (socket, _) = server.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(socket).await.unwrap();
            while let Some(Ok(message)) = ws.next().await {
                if message.is_text() {
                    ws.send(message).await.unwrap();
                }
            }
        });
        let proxy = Proxy::parse(&format!("127.0.0.1:{port}")).unwrap();
        let url = format!("ws://127.0.0.1:{server_port}/");
        let mut connected =
            crate::websocket::connect_via(&url, &crate::websocket::Options::default(), Some(&proxy))
                .await
                .unwrap();
        connected.socket.send(Message::text("hi")).await.unwrap();
        let echoed = connected.socket.next().await.unwrap().unwrap();
        assert_eq!(echoed.into_text().unwrap().as_str(), "hi");
        assert_eq!(seen.lock().as_slice(), [format!("CONNECT 127.0.0.1:{server_port} HTTP/1.1")]);
    }

    #[tokio::test]
    async fn a_proxy_that_refuses_the_tunnel_is_a_connect_error() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = [0; 1024];
            let _ = socket.read(&mut buffer).await;
            socket.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n").await.unwrap();
        });
        let proxy = Proxy::parse(&format!("127.0.0.1:{port}")).unwrap();
        let error = crate::websocket::connect_via(
            "ws://127.0.0.1:9/",
            &crate::websocket::Options::default(),
            Some(&proxy),
        )
        .await
        .err()
        .unwrap();
        assert!(error.to_string().contains("407"), "{error}");
    }

    #[test]
    fn base64_pads_as_the_standard_does() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}
