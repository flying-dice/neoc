Feature: A call that cannot be made is refused in Lute's words
  As a script author
  I want serve, request, websocket and upgrade to refuse what they cannot take as Lute does
  So that the error I catch or read says the same thing under either runtime

  Reference: Lute v1.0.0 `lute/net/src` (`server.cpp` `serve` and `server_upgrade`, `client.cpp` `request`,
  `client_websocket.cpp` `websocket`): `luaL_checkstring` and `luaL_checktype` refuse an argument with `invalid argument
  #<n> to '<function>' (<type> expected, got <type>)` or `missing argument #<n> to '<function>' (<type> expected)`, and
  `luaL_error` words the rest: `serve requires a handler function or config table`, `config table requires a handler
  function, websocket config, or both`. A message comes after the position of the line that called, except when the call
  is made by native code (`pcall(net.client.request)`), which has none. Each expected line is what the pinned macOS Lute
  prints for the same script (`scripts/lute.sh run main.luau`); no scenario needs a container. Variants of one error
  (each argument, each type) are unit tests.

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

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: Each entry point refuses what is not what it takes, and says what it got
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local function show(label, ok, message)
      	print(label .. ":", ok, (string.gsub(tostring(message), "\n", "\\n")))
      end
      local function handler()
      	return ""
      end
      show("serve with nothing", pcall(net.server.serve))
      show("serve with a number", pcall(net.server.serve, 1))
      show("serve with an empty table", pcall(net.server.serve, {}))
      show("serve with a table that holds no function", pcall(net.server.serve, { handler = 1, websocket = 2 }))
      show("request with nothing", pcall(net.client.request))
      show("request with a table", pcall(net.client.request, {}))
      show("request with a boolean", pcall(net.client.request :: (string) -> unknown, true))
      show("request with nil", pcall(net.client.request :: (string) -> unknown, nil))
      show("websocket with nothing", pcall(net.client.websocket))
      show("websocket with a table", pcall(net.client.websocket, {}))
      local server = net.server.serve({ port = 0, handler = handler })
      show("upgrade with nothing", pcall(server.upgrade))
      show("upgrade with a number", pcall(server.upgrade, 1, 2))
      show("upgrade with one table", pcall(server.upgrade, {}))
      show("upgrade a table that is no request", pcall(server.upgrade, {}, {}))
      show("upgrade a request that cannot upgrade", pcall(server.upgrade, {}, setmetatable({}, {})))
      show("the same, at a line", pcall(function()
      	return server.upgrade(1, 2)
      end))
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      serve with nothing:	false	serve requires a handler function or config table
      serve with a number:	false	serve requires a handler function or config table
      serve with an empty table:	false	config table requires a handler function, websocket config, or both
      serve with a table that holds no function:	false	config table requires a handler function, websocket config, or both
      request with nothing:	false	missing argument #1 to 'request' (string expected)
      request with a table:	false	invalid argument #1 to 'request' (string expected, got table)
      request with a boolean:	false	invalid argument #1 to 'request' (string expected, got boolean)
      request with nil:	false	invalid argument #1 to 'request' (string expected, got nil)
      websocket with nothing:	false	missing argument #1 to 'websocket' (string expected)
      websocket with a table:	false	invalid argument #1 to 'websocket' (string expected, got table)
      upgrade with nothing:	false	missing argument #1 to 'server_upgrade' (table expected)
      upgrade with a number:	false	invalid argument #1 to 'server_upgrade' (table expected, got number)
      upgrade with one table:	false	missing argument #2 to 'server_upgrade' (table expected)
      upgrade a table that is no request:	true	false
      upgrade a request that cannot upgrade:	true	false
      the same, at a line:	false	./main.luau:25: invalid argument #1 to 'server_upgrade' (table expected, got number)
      """

  @neoc-only
  Scenario: A request body past 64 MiB is answered 413 without the handler running
    Lute's server reads a body of any length into memory and offers no limit; neoc holds one body whole outside the VM's
    accounting, so it reads at most 64 MiB and answers `413 Payload Too Large` to a longer one, without running the
    handler (story 030 records the difference). This scenario is neoc's own, and is not compared with Lute.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local count = 0
      local server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		count += 1
      		return tostring(#req.body)
      	end,
      })
      local base = `127.0.0.1:{server.port}`
      local limit = 64 * 1024 * 1024
      local r = net.client.request(base .. "/", { method = "POST", body = string.rep("a", limit) })
      print(r.status, r.body)
      r = net.client.request(base .. "/", { method = "POST", body = string.rep("a", limit + 1) })
      print(r.status, r.body)
      print(count)
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      200	67108864
      413	Payload Too Large
      1
      """
