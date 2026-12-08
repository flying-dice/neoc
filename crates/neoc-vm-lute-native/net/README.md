# neoc-vm-lute-net: `@lute/net`

Lute's `@lute/net` module for neoc: `net.client.request` and `net.client.websocket` (curl in Lute), and
`net.server.serve` (uWebSockets in Lute), as callbacks. A script loads it with `require("@lute/net")`, or the
client and the server alone with `require("@lute/net/client")` and `require("@lute/net/server")`, once each is
granted (`neoc run --allow @lute/net`, `NEOC_ALLOW`, `neoc.json` or `-A`). The grant trusts the script with everything
the module can do: requests and WebSocket connections to any host, and servers on any port of this machine
([decision 031](../../neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)).

The client is `neoc-net` (rustls against the platform's trust store, the proxies curl reads from the environment as
`@lute/process.env` leaves it); the server is hyper's HTTP/1.1 on tokio's sockets, upgraded to tungstenite's
WebSockets. The network work runs on tokio, outside the VM: a server answers its sockets while the script runs and
waits for the script only for what the script decides (a handler's response). What the script is told of an event (a
request, a WebSocket that opens, a message, a close) runs its callback on a thread of its own through the scheduler,
as Lute's `scheduleLuauCallback` does, and a live server or client WebSocket keeps the run alive, as its libuv handle
keeps Lute's loop alive.

## The reference

Lute v1.0.0, pinned as the submodule `crates/neoc-vm-lute/lute`:

- `definitions/net.luau`: the API (`client.request`, `client.websocket`, `server.serve`).
- `lute/net/src/client.cpp`, `client_websocket.cpp`, `server.cpp`: the behaviour, which wins where it differs from the
  definitions (a string handler result is a `200` of `text/html`; a `close` frame with no code reaches the server's
  `close` as `1005`; a numeric port arrives as a string or a number).

Where neoc differs from Lute, story 030 records it
(`crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md`), and the features say so in the scenario:

- **Words that are curl's in Lute.** A request that cannot connect, or that cannot resolve, and a chain of redirects
  that never ends are worded as curl words them (`Failed to connect to <host> port <port> after <n> ms: Could not
  connect to server`, `Could not resolve host: <host>`, `Maximum (30) redirects followed`; the milliseconds differ from
  run to run, so a scenario compares the shape). A WebSocket that cannot connect, a `Location` that cannot be followed
  and a proxy that cannot be used keep the words of neoc's HTTP layer (`@neoc-only` scenarios).
- **What neoc does not build.** `tls` on a server is refused with a clear error; a proxy is `http://` (curl takes
  `https://` and SOCKS too); a response's header names are lower case and those of the last response of a redirect
  chain; a POST or PUT with no body carries `Content-Length: 0`; a hop to another origin also drops `Origin` and
  `Host`; a request body is read up to 64 MiB and a longer one is answered `413`; a response status outside 100-999
  is answered `500`, where Lute writes it as it is; an IPv6 `no_proxy` range matches (Lute's curl does not); two
  servers of one process that both ask for `reuseport` share a port (Lute refuses the second in one process).
- **Where Lute is buggy, neoc is not** (`@lute-bug` scenarios, each citing a file in `.issues/lute/`): closing a
  server twice or from its own handler, a header whose name is a number, a request to a server through a proxy
  (`505`), and a message sent from `open`.
- **Where neoc followed Lute's C++ to the byte** (found by comparing, and kept by scenarios): a string result, an
  error and a header value end at a NUL; a query value is decoded as uWebSockets decodes it, bytes that are no hex
  digit included; `no_proxy` is split at commas and an entry is its first token; a light userdata is no handle.

## Layout

| Path | What |
| --- | --- |
| `src/lib.rs` | the module table, the argument checks worded as Lute words them, the payloads of a WebSocket message |
| `src/client.rs` | `request` (curl's defaults, redirects, proxies) and `websocket`, and the connection's task |
| `src/server.rs` | `serve`: the request table, the response, the upgrade, the WebSocket handles |
| `src/lib_tests.rs`, `src/client_tests.rs` | unit tests: the variants the stories leave out and the failures only the system causes, through seams |
| `features/*.feature` | the module's capabilities as user stories, run against the built `neoc` |

## Tests

The features are the black-box specification: each is a story in the user's words, and each scenario runs a Luau
script through the built `neoc` binary, granted as a user grants it, and checks what it printed and its exit status.
Each expected output is what the pinned Lute prints for the same script (`scripts/lute.sh run main.luau`; for the
`reuseport` scenario also Lute's image, `ghcr.io/luau-lang/lute:1.0.0`). The servers and clients are all on the
loopback address and port 0, in one script or in two `neoc` processes that meet at files; a scenario waits on the
events it needs (a ready file, a flag a callback sets), never on a sleep. They run in `neoc`'s cucumber suite
(`crates/neoc/tests/features.rs`), which finds the `features/` folder of every runtime crate. The unit tests cover
the variants the stories leave out (each argument, each proxy rule, each status) and the failures only the system can
cause.

```sh
# the unit tests
cargo test -p neoc-vm-lute-net

# this crate's features alone, against the neoc cargo builds (an absolute --input replaces the folders the runner finds)
cargo test -p neoc --test features -- --input "$PWD/crates/neoc-vm-lute-native/net/features/*.feature"

# both coverage gates for this crate (white box: the unit tests; black box: the instrumented neoc driven by these
# features alone), each 100% of the lines of src/ less those marked `coverage-excluded` (both gates) or
# `coverage-unit-only` (the black box); the markers are listed and counted at the end
scripts/lute.sh run scripts/lute-coverage.luau target/coverage-net both neoc-vm-lute-net
```
