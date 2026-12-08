--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/websocket")`.

--- A stream of `T` that may end in an error `E`.
type mlua_Stream<T, E> = {
	--- The next item: `(item, nil)`, `(nil, error)`, or `(nil, nil)` at the end. Yields while it waits.
	next: (self: mlua_Stream<T, E>) -> (T?, E?),
	--- An iterator over the items for a `for` loop: the stream's error is raised.
	items: (self: mlua_Stream<T, E>) -> () -> T?,
	--- Stops reading: later `next` calls return `(nil, nil)`.
	close: (self: mlua_Stream<T, E>) -> (),
}

--- How `connect` connects.
export type ConnectOptions = {
	--- Headers to add to the upgrade request (`Authorization`, `Origin`); no `Origin` is sent unless given. The
	--- upgrade's own headers (`Upgrade`, `Connection`, `Sec-WebSocket-*`) are refused. Default: `{}`.
	headers: { [string]: string }?,
	--- The subprotocols to offer, in order of preference; `protocol` is the one the server chose. Default: `[]`.
	protocols: { string }?,
	--- PEM certificates to trust instead of the platform's.
	ca_pem: string?,
	--- Seconds the TCP connect, the TLS handshake and the upgrade may take together. Default: `10.0`.
	connect_timeout: number?,
}

--- A message the peer sent.
export type Message = {
	--- Text or bytes.
	kind: MessageKind,
	--- The message: a string whatever its bytes.
	data: string,
}

--- What a message holds.
--- - `text`: Text: UTF-8.
--- - `binary`: Bytes.
export type MessageKind = "text" | "binary"

--- Which time limit a `timed_out` connection passed.
--- - `connect_timeout`: The TCP connect, the TLS handshake and the upgrade took longer than `connect_timeout`.
--- - `system`: The operating system gave up on the connection by a limit of its own.
export type TimeLimit = "connect_timeout" | "system"

--- An open WebSocket. Copies of the handle are the same socket; when the last one goes, the socket closes.
export type WebSocket = {
	--- The URL connected to. Read-only.
	url: string,
	--- The subprotocol the server chose; `nil` when it chose none. Read-only.
	protocol: string?,
	--- The IP address of this end of the connection: the address this machine has on the way to the peer. Read-only.
	local_address: string,
	--- The close code the peer sent (1000 for a normal close, 1005 when its close frame had none); `nil` while
	--- the socket is open. Read-only.
	close_code: number?,
	--- The reason the peer gave with its close; `nil` while the socket is open. Read-only.
	close_reason: string?,
	--- Send `text` as a text message. Waits while the peer is not reading.
	---
	--- Yields the calling coroutine while it waits.
	send: (self: WebSocket, text: string) -> (boolean?, WebSocketError?),
	--- Send `data` as a binary message. Waits while the peer is not reading.
	---
	--- Yields the calling coroutine while it waits.
	send_binary: (self: WebSocket, data: string | buffer) -> (boolean?, WebSocketError?),
	--- Send a ping (with up to 125 bytes of `data`); the peer's pong is not given to the script.
	---
	--- Yields the calling coroutine while it waits.
	ping: (self: WebSocket, data: (string | buffer)?) -> (boolean?, WebSocketError?),
	--- The next message: `(message, nil)`; `(nil, nil)` once the socket is closed; or `(nil, err)` when the
	--- connection failed.
	---
	--- Yields the calling coroutine while it waits.
	receive: (self: WebSocket) -> (Message?, WebSocketError?),
	--- The messages, read as they come: `next()` or `items()`, ending when the socket closes.
	messages: (self: WebSocket) -> mlua_Stream<Message, WebSocketError>,
	--- Close the socket: send a close frame with `code` (1000 when not given; 1000, or 3000 to 4999) and
	--- `reason` (at most 123 bytes), and return. `receive` gives what the peer sent before its answer, then
	--- `nil`. Closing again does nothing.
	---
	--- Yields the calling coroutine while it waits.
	close: (self: WebSocket, code: number?, reason: string?) -> (boolean?, WebSocketError?),
}

--- The kinds of `WebSocketError`.
export type WebSocketErrorKind = "invalid_input" | "invalid_url" | "connect" | "tls" | "timed_out" | "status" | "protocol" | "connection_lost" | "closed" | "other"

--- Why a connection or a call failed. `reason` is for a person or a log.
export type WebSocketError =
	--- An option, a header, a close code or a reason was refused before anything was sent.
	{ kind: "invalid_input", reason: string, message: string, op: string }
	--- The URL is not a `ws` or `wss` URL with a host.
	| { kind: "invalid_url", reason: string, message: string, op: string }
	--- No connection could be made: the name did not resolve, or the host refused or could not be reached.
	| { kind: "connect", reason: string, message: string, op: string }
	--- The TLS handshake failed, usually over the certificate.
	| { kind: "tls", reason: string, message: string, op: string }
	--- A time limit passed.
	| { kind: "timed_out", limit: TimeLimit, reason: string, message: string, op: string }
	--- The server answered the upgrade with an HTTP status instead (`401`, `403`, `404`).
	| { kind: "status", code: number, body: string, message: string, op: string }
	--- The peer broke the protocol: an upgrade or a frame that is not what RFC 6455 says, or a message over
	--- 64 MiB.
	| { kind: "protocol", reason: string, message: string, op: string }
	--- The connection failed after it was made.
	| { kind: "connection_lost", reason: string, message: string, op: string }
	--- The socket is closed (by `close`, by the peer, or by the engine shutting down), or a transport took it
	--- over (`WebSocket::take_lines`).
	| { kind: "closed", reason: string, message: string, op: string }
	--- Anything else, reported and never hidden.
	| { kind: "other", reason: string, message: string, op: string }

local websocket: {
	--- Connect to `url` (`ws://` or `wss://`) and complete the upgrade.
	---
	--- ```luau
	--- local ws, err = websocket.connect("ws://127.0.0.1:1/socket", { connect_timeout = 2 })
	--- if ws == nil then
	---     assert(err ~= nil and (err.kind == "connect" or err.kind == "timed_out"))
	--- end
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	connect: (url: string, opts: ConnectOptions?) -> (WebSocket?, WebSocketError?),
} = nil :: any

return websocket
