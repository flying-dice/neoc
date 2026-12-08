--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/http")`.
local json = require("./json")

--- A stream of `T` that may end in an error `E`.
type mlua_Stream<T, E> = {
	--- The next item: `(item, nil)`, `(nil, error)`, or `(nil, nil)` at the end. Yields while it waits.
	next: (self: mlua_Stream<T, E>) -> (T?, E?),
	--- An iterator over the items for a `for` loop: the stream's error is raised.
	items: (self: mlua_Stream<T, E>) -> () -> T?,
	--- Stops reading: later `next` calls return `(nil, nil)`.
	close: (self: mlua_Stream<T, E>) -> (),
}

--- Why the operating system refused an address.
--- - `addr_in_use`: Another socket is bound to the address.
--- - `addr_not_available`: The address is not one of this machine's.
--- - `permission_denied`: The process may not bind the address (a port below 1024, say).
--- - `other`: Any other failure (a host name that does not resolve, say).
export type BindCause = "addr_in_use" | "addr_not_available" | "permission_denied" | "other"

--- One server-sent event.
export type Event = {
	--- Its type: the stream's `event:` field, or `"message"`.
	event: string,
	--- Its data: the `data:` lines, joined with `"\n"`.
	data: string,
	--- The last event id the stream set (`id:`), which a reconnect sends as `Last-Event-ID`; `""` when none.
	id: string,
}

--- How `events` connects, and reconnects.
export type EventsOptions = {
	--- Headers to send, by name (`Authorization`). `Accept: text/event-stream` is sent unless given here. Default: `{}`.
	headers: { [string]: string }?,
	--- PEM certificates to trust instead of the platform's.
	ca_pem: string?,
	--- Seconds each connection's TCP connect and TLS handshake may take. Default: `10.0`.
	connect_timeout: number?,
	--- Seconds without data before a connection is given up (and opened again). No limit when not given: a
	--- quiet stream is not a broken one.
	idle_timeout: number?,
	--- Open the stream again when it ends or its connection fails, as the HTML standard's `EventSource` does;
	--- `false` ends the stream with its first connection. Default: `true`.
	reconnect: boolean?,
	--- Seconds to wait before a reconnection, until the server's `retry:` says otherwise. Default: `3.0`.
	retry: number?,
	--- The most bytes one event may take while it is read (its lines, until the blank line that ends it); a
	--- longer one ends the stream with `too_large`. Default: `67108864`.
	max_body: number?,
}

--- The kinds of `FetchError`.
export type FetchErrorKind = "invalid_input" | "invalid_url" | "connect" | "tls" | "timed_out" | "too_many_redirects" | "too_large" | "connection_lost" | "bad_response" | "status" | "cancelled" | "other"

--- Why a request failed. The kind means the same on every platform; `reason` is for a person or a log. A response
--- with a 4xx or 5xx status is a response, not an error.
export type FetchError =
	--- An option, a header, the method or the body was refused before anything was sent, or a call came after the
	--- thing it acts on was done (a write after `finish`).
	{ kind: "invalid_input", reason: string, message: string, op: string }
	--- The URL (or a redirect's `Location`) is not an `http` or `https` URL with a host.
	| { kind: "invalid_url", reason: string, message: string, op: string }
	--- No connection could be made: the name did not resolve, or the host refused or could not be reached.
	| { kind: "connect", reason: string, message: string, op: string }
	--- The TLS handshake failed, usually over the certificate.
	| { kind: "tls", reason: string, message: string, op: string }
	--- A time limit passed: connecting, no data arriving, or the whole request.
	| { kind: "timed_out", limit: TimeLimit, reason: string, message: string, op: string }
	--- More redirects than `max_redirects` allows.
	| { kind: "too_many_redirects", max_redirects: number, message: string, op: string }
	--- A body read whole, or a line or a server-sent event being read from it, is longer than `max_body`.
	| { kind: "too_large", max_body: number, message: string, op: string }
	--- The connection ended or failed after it was made, before the response was complete.
	| { kind: "connection_lost", reason: string, message: string, op: string }
	--- The server answered with something that is not what was asked for: not valid HTTP, a body that is not JSON
	--- for `json()`, an event stream that is not `text/event-stream`.
	| { kind: "bad_response", reason: string, message: string, op: string }
	--- An event stream was answered with a status other than 200.
	| { kind: "status", code: number, message: string, op: string }
	--- The response was cancelled (`cancel()`) while this read waited on it.
	| { kind: "cancelled", message: string, op: string }
	--- Anything else, reported and never hidden.
	| { kind: "other", reason: string, message: string, op: string }

--- How `fetch` sends a request, and the limits it keeps to.
export type FetchOptions = {
	--- The method; a standard one in any case is the standard one (`post` is `POST`). Default: `"GET"`.
	method: string?,
	--- Headers to send, by name. A `Content-Length` that is not the body's length is refused, a `Host` replaces
	--- the built-in one, and a name given twice in any case or a `Transfer-Encoding` is refused. Default: `{}`.
	headers: { [string]: string }?,
	--- The body, sent with its length. A request that carries content (`POST`, `PUT`, `PATCH`) with none says
	--- `Content-Length: 0`.
	body: string?,
	--- PEM certificates to trust instead of the platform's, on every hop.
	ca_pem: string?,
	--- Seconds the TCP connect and the TLS handshake may take. Default: `10.0`.
	connect_timeout: number?,
	--- Seconds without data moving in either direction; reset whenever any does. Default: `60.0`.
	idle_timeout: number?,
	--- Seconds the whole request may take, redirects and every read of the body included. No limit when not
	--- given.
	timeout: number?,
	--- Follow 301, 302, 303, 307 and 308; `false` returns the 3xx. Default: `true`.
	follow_redirects: boolean?,
	--- The most redirects to follow; one more is a `too_many_redirects` error. Default: `16`.
	max_redirects: number?,
	--- The most bytes `text()` and `json()` read, and the longest line `lines()` keeps; past it they fail with
	--- `too_large`. `read()` is not capped. Default: `67108864`.
	max_body: number?,
}

--- A request whose body is being written. Copies of the handle are the same request.
export type Request = {
	--- Send `chunk` as the next piece of the body. Waits while the server is not reading. `(nil, err)` when the
	--- request has failed or ended (`finish` gives why) or was finished.
	---
	--- Yields the calling coroutine while it waits.
	write: (self: Request, chunk: string | buffer) -> (boolean?, FetchError?),
	--- End the body and wait for the response: the response as `fetch` returns it, or why the request failed.
	--- Once only.
	---
	--- Yields the calling coroutine while it waits.
	finish: (self: Request) -> (Response?, FetchError?),
}

--- How `request` sends a request whose body is written as it goes.
export type RequestOptions = {
	--- The method; `POST` when not given. Default: `"POST"`.
	method: string?,
	--- Headers to send, by name. The body is sent chunked: a `Content-Length` or a `Transfer-Encoding` is
	--- refused. Default: `{}`.
	headers: { [string]: string }?,
	--- PEM certificates to trust instead of the platform's, on every hop.
	ca_pem: string?,
	--- Seconds the TCP connect and the TLS handshake may take. Default: `10.0`.
	connect_timeout: number?,
	--- Seconds without data moving in either direction; reset whenever any does. Time the script takes between
	--- two writes counts: a server waits that long too. Default: `60.0`.
	idle_timeout: number?,
	--- Seconds the whole request may take, from `request` to the end of the response's body. No limit when
	--- not given.
	timeout: number?,
	--- Follow 301, 302 and 303 (which drop the body); a 307 or 308 asks for the body again, which was sent
	--- once, and fails. `false` returns the 3xx. Default: `true`.
	follow_redirects: boolean?,
	--- The most redirects to follow. Default: `16`.
	max_redirects: number?,
	--- The most bytes the response's `text()` and `json()` read, and the longest line its `lines()` keeps. Default: `67108864`.
	max_body: number?,
}

--- A response: its status and headers, and its body, read once. Copies of the handle are the same response.
export type Response = {
	--- The status code. Read-only.
	status: number,
	--- The status is 2xx. Read-only.
	ok: boolean,
	--- One value under each lower-case name. A header sent more than once is joined with `", "`, `set-cookie`
	--- with `"\n"`, and bytes that are not UTF-8 become U+FFFD. Built on every read. Read-only.
	headers: { [string]: string },
	--- The URL the response came from: the last one of the redirect chain. Read-only.
	url: string,
	--- A redirect was followed on the way. Read-only.
	redirected: boolean,
	--- A header by name, in any case; `nil` when the response has none.
	header: (self: Response, name: string) -> string?,
	--- The next piece of the body as it arrived: `(chunk, nil)`, `(nil, nil)` at the end, or `(nil, err)`.
	--- A read waiting when the response is cancelled ends with `cancelled`.
	---
	--- Yields the calling coroutine while it waits.
	read: (self: Response) -> (string?, FetchError?),
	--- The rest of the body, as one string (whatever its bytes), at most `max_body` bytes. `""` once read.
	--- One waiting when the response is cancelled ends with `cancelled`.
	---
	--- Yields the calling coroutine while it waits.
	text: (self: Response) -> (string?, FetchError?),
	--- The rest of the body parsed as JSON: a `@neoc/json` handle for an object or an array, a Lua value for a
	--- string, a number or a boolean, `nil` for `null`. A body that is not JSON is `bad_response`.
	---
	--- Yields the calling coroutine while it waits.
	json: (self: Response) -> (json.Node?, FetchError?),
	--- Read selected top-level fields from a JSON object into one @neoc/json handle. Missing keys are omitted.
	--- The entire body is validated and counts toward `max_body`. Unselected values are not retained.
	---
	--- Yields the calling coroutine while it waits.
	json_fields: (self: Response, fields: { string }) -> (json.Object?, FetchError?),
	--- The rest of the body as lines, without their `\n` or `\r\n`, read as they arrive: `next()` or
	--- `items()`. Bytes that are not UTF-8 become U+FFFD.
	--- Cancelled, the stream gives `cancelled` and ends. A line longer than `max_body` ends it with `too_large`,
	--- and the connection is closed.
	---
	--- Yields the calling coroutine while it waits.
	lines: (self: Response) -> (mlua_Stream<string, FetchError>?, FetchError?),
	--- Stop reading the body: its connection is closed. A read that waits on it (`read`, `text`, `json`, a
	--- `lines()` stream) ends with `cancelled`; a read after it gives the end. It does not wait for those reads.
	cancel: (self: Response) -> (),
}

--- The kinds of `ServeError`.
export type ServeErrorKind = "invalid_glob" | "walk" | "bind"

--- Why a static server did not start.
export type ServeError =
	--- The pattern is not a glob.
	{ kind: "invalid_glob", pattern: string, reason: string, message: string, op: string }
	--- The files under the pattern's fixed prefix could not be listed: the directory is not there, or one
	--- under it cannot be read.
	| { kind: "walk", path: string?, reason: string, message: string, op: string }
	--- The address could not be bound.
	| { kind: "bind", addr: string, cause: BindCause, reason: string, message: string, op: string }

--- Where `serve_static` listens.
export type ServeOptions = {
	--- The address to bind: `"127.0.0.1"` for this machine only. Default: `"0.0.0.0"`.
	host: string?,
	--- The port to bind. Default: `8080`.
	port: number?,
}

--- Which time limit a `timed_out` request passed: the option that sets it, or the operating system's own.
--- - `connect_timeout`: Connecting (the name lookup, the TCP connect and the TLS handshake) took longer than `connect_timeout`.
--- - `idle_timeout`: No data moved in either direction for `idle_timeout`.
--- - `timeout`: The whole request, redirects and body included, took longer than `timeout`.
--- - `system`: The operating system gave up on the connection by a limit of its own.
export type TimeLimit = "connect_timeout" | "idle_timeout" | "timeout" | "system"

local http: {
	--- Send a request and return its response as soon as its head has arrived: the body is read with `read`,
	--- `lines`, `text` or `json`. A 4xx or 5xx status is a response (`ok` is `false`), not an error.
	---
	--- ```luau
	--- local res, err = http.fetch("http://127.0.0.1:1/", { connect_timeout = 2 })
	--- if res == nil then
	---     assert(err ~= nil and (err.kind == "connect" or err.kind == "timed_out"))
	--- end
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	fetch: (url: string, opts: FetchOptions?) -> (Response?, FetchError?),
	--- Start a request whose body the script writes as it goes (`write`), sent chunked; `finish` ends the body and
	--- returns the response. Returns at once: the connection is made meanwhile, and the first `write` waits for it.
	---
	--- ```luau
	--- local upload = assert(http.request("http://127.0.0.1:1/upload", { method = "PUT", connect_timeout = 2 }))
	--- local wrote, err = upload:write("hello")
	--- if not wrote then
	---     local _, why = upload:finish()
	---     assert(why ~= nil)
	--- end
	--- ```
	request: (url: string, opts: RequestOptions?) -> (Request?, FetchError?),
	--- Connect to a stream of server-sent events (`text/event-stream`) and return its events, read with `next()`
	--- or `items()`. The first connection is made before this returns: a refusal of it is this call's error. Later
	--- ones reconnect on their own (`reconnect`); `close()` ends the stream.
	---
	--- ```luau
	--- local events, err = http.events("http://127.0.0.1:1/stream", { connect_timeout = 2 })
	--- if events == nil then
	---     assert(err ~= nil and (err.kind == "connect" or err.kind == "timed_out"))
	--- end
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	events: (url: string, opts: EventsOptions?) -> (mlua_Stream<Event, FetchError>?, FetchError?),
	--- Serve the files matching `glob_pattern` over HTTP/1.1, with an index of them at `/`. The call blocks while
	--- the server runs: until Ctrl-C, or until an embedder stops the script's background work or shuts it down;
	--- then it returns `true`. A server that cannot start returns the error instead.
	---
	--- ```luau
	--- local served, err = http.serve_static("screenshots/**/*.png", { host = "127.0.0.1", port = 8080 })
	--- if not served and err ~= nil and err.kind == "bind" and err.cause == "addr_in_use" then
	---     print("port 8080 is taken")
	--- end
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	serve_static: (glob_pattern: string, opts: ServeOptions?) -> (boolean?, ServeError?),
} = nil :: any

return http
