Feature: Send a request through the proxy the environment names
  As someone running a script behind a proxy
  I want requests to go through the proxy my environment names
  So that a script works as it does under Lute, where curl reads the same variables

  Reference: Lute v1.0.0 `lute/net/src/client.cpp` (libcurl): curl reads `http_proxy` (never `HTTP_PROXY`), then
  `all_proxy` / `ALL_PROXY` for an `http://` URL, and `no_proxy` / `NO_PROXY` to leave hosts out, from the environment as
  `@lute/process.env` leaves it. Each is as curl reads it, checked against the pinned macOS Lute with a proxy that is not
  Lute's own (a plain socket that printed what it was sent: `GET http://<host>/<path> HTTP/1.1`). The scenarios here use
  neoc's server as the proxy, which Lute's cannot be: uWebSockets answers an absolute-form request target (what a client
  sends a proxy) with `505 HTTP Version Not Supported`
  (`.issues/lute/a-server-refuses-an-absolute-form-request-target.md`), so neither runs under Lute and neither is
  compared with it. A server's handler sees the whole URL as the request's path.

  Background: no proxy variable of the caller's is in the way
    Given the environment variable `http_proxy` is ``
    Given the environment variable `HTTP_PROXY` is ``
    Given the environment variable `https_proxy` is ``
    Given the environment variable `HTTPS_PROXY` is ``
    Given the environment variable `ws_proxy` is ``
    Given the environment variable `WS_PROXY` is ``
    Given the environment variable `wss_proxy` is ``
    Given the environment variable `WSS_PROXY` is ``
    Given the environment variable `all_proxy` is ``
    Given the environment variable `ALL_PROXY` is ``
    Given the environment variable `no_proxy` is ``
    Given the environment variable `NO_PROXY` is ``

  @lute-bug
  Scenario: A request goes to the proxy a variable names, unless no_proxy covers the host
    Lute cannot run this script: its server refuses the request a client sends a proxy
    (`.issues/lute/a-server-refuses-an-absolute-form-request-target.md`). neoc's server hands the handler the target as it
    was sent, the whole URL. This scenario is neoc's, and is not compared with Lute.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local process = require("@lute/process")
      local seen = {}
      local proxy = net.server.serve({
      	port = 0,
      	handler = function(req)
      		table.insert(seen, `{req.method} {string.gsub(req.path, ":%d+", ":<port>")}`)
      		return "via proxy"
      	end,
      })
      local origin = net.server.serve({
      	port = 0,
      	handler = function()
      		return "direct"
      	end,
      })
      for _, name in { "http_proxy", "HTTP_PROXY", "https_proxy", "all_proxy", "ALL_PROXY", "no_proxy", "NO_PROXY" } do
      	process.env[name] = nil
      end
      local function get()
      	seen = {}
      	local r = net.client.request(`http://127.0.0.1:{origin.port}/thing?x=1`)
      	return `{r.body} ({table.concat(seen, ";")})`
      end
      print("no variable", get())
      process.env.http_proxy = `http://127.0.0.1:{proxy.port}`
      print("http_proxy", get())
      process.env.no_proxy = "127.0.0.1"
      print("no_proxy names the host", get())
      process.env.no_proxy = "10.0.0.0/8,example.com"
      print("no_proxy names others", get())
      process.env.no_proxy = nil
      process.env.http_proxy = nil
      process.env.all_proxy = `http://127.0.0.1:{proxy.port}`
      print("all_proxy", get())
      process.env.all_proxy = nil
      proxy.close()
      origin.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      no variable	direct ()
      http_proxy	via proxy (GET http://127.0.0.1:<port>/thing)
      no_proxy names the host	direct ()
      no_proxy names others	via proxy (GET http://127.0.0.1:<port>/thing)
      all_proxy	via proxy (GET http://127.0.0.1:<port>/thing)
      """

  @lute-bug
  @unix
  Scenario: HTTP_PROXY is not read, as curl never reads it
    The same absolute-form refusal keeps Lute from running this script (`.issues/lute/a-server-refuses-an-absolute-form-request-target.md`),
    and where the system's environment names are not case-sensitive (Windows) `HTTP_PROXY` is `http_proxy`, so the scenario
    runs on Unix systems; the unit tests prove the rule through a case-sensitive map on every system.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local process = require("@lute/process")
      local proxy = net.server.serve({
      	port = 0,
      	handler = function()
      		return "via proxy"
      	end,
      })
      local origin = net.server.serve({
      	port = 0,
      	handler = function()
      		return "direct"
      	end,
      })
      process.env.HTTP_PROXY = `http://127.0.0.1:{proxy.port}`
      print("HTTP_PROXY is not read", net.client.request(`http://127.0.0.1:{origin.port}/`).body)
      process.env.HTTP_PROXY = nil
      proxy.close()
      origin.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `HTTP_PROXY is not read	direct`

  @neoc-only
  Scenario: A proxy that cannot be used fails the request in neoc's words, and never shows its password
    curl words a refused proxy as it words a refused host (`Failed to connect to ...`); neoc's HTTP layer words it as
    it does for any request, and names the variable of a proxy it cannot make sense of (story 030 records the
    difference).

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local process = require("@lute/process")
      local server = net.server.serve({
      	port = 0,
      	handler = function()
      		return ""
      	end,
      })
      local port = server.port
      server.close()
      local function failure(label)
      	local ok, message = pcall(net.client.request :: (string) -> unknown, "http://127.0.0.1:1/")
      	-- neoc names the variable of a proxy that cannot be used and never its value, which may hold a password
      	print(label, ok, (string.match(tostring(message), "^network request failed: ") or message), (string.find(tostring(message), "secret", 1, true)))
      end
      process.env.http_proxy = `http://user:secret@127.0.0.1:{port}`
      failure("a proxy that refuses")
      process.env.http_proxy = "not a proxy"
      local ok, message = pcall(net.client.request :: (string) -> unknown, "http://127.0.0.1:1/")
      print("a proxy that is not an address", ok, (string.gsub(tostring(message), "(the proxy in `[%w_]+`):.*", "%1")))
      process.env.http_proxy = "socks5://127.0.0.1:1"
      ok, message = pcall(net.client.request :: (string) -> unknown, "http://127.0.0.1:1/")
      print("a proxy of a kind not built", ok, (string.gsub(tostring(message), "(the proxy in `[%w_]+`):.*", "%1")))
      process.env.http_proxy = nil
      """
    When I run neoc run --allow @lute/net --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      a proxy that refuses	false	network request failed: 	nil
      a proxy that is not an address	false	network request failed: the proxy in `http_proxy`
      a proxy of a kind not built	false	network request failed: the proxy in `http_proxy`
      """
