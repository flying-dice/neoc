Feature: Listen on a port and close the server
  As a script author
  I want serve to listen at once and close to stop it
  So that a script can run a server for as long as it needs one and start another on the same port

  Reference: Lute v1.0.0 `lute/net/src/server.cpp` `serve` and `closeServer`: `serve(handler | config)` listens before it
  returns, on `hostname` (`127.0.0.1`) and `port` (3000; 0 picks a free one), and returns `{ hostname, port, close,
  upgrade }`; `close()` stops the server, frees its port and answers true. A port that cannot be listened on raises `failed
  to listen on port <port>, is it already in use? consider the reuseport option`. Each expected output is what the pinned
  macOS Lute prints for the same script (`scripts/lute.sh run main.luau`); scripts print no port number, which differs
  from run to run.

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

  Scenario: A server listens at once on the host and port it was given, and answers
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	hostname = "127.0.0.1",
      	port = 0,
      	handler = function()
      		return "config"
      	end,
      })
      print(server.hostname, server.port > 0, typeof(server.close), typeof(server.upgrade))
      print(net.client.request(`127.0.0.1:{server.port}/`).body)
      local named = net.server.serve({
      	hostname = "localhost",
      	port = 0,
      	handler = function()
      		return "named"
      	end,
      })
      print(named.hostname, named.port > 0, named.port ~= server.port)
      print(net.client.request(`localhost:{named.port}/`).body)
      local counted = net.server.serve({
      	port = 0,
      	handler = function()
      		return "default host"
      	end,
      })
      print(counted.hostname)
      named.close()
      server.close()
      counted.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      127.0.0.1	true	function	function
      config
      localhost	true	true
      named
      127.0.0.1
      """

  # untyped: it gives the port as a string: Lute's types refuse it, and the runtime takes it as its text
  @untyped
  Scenario: A port given as text is read as its number
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local named = net.server.serve({
      	hostname = "localhost",
      	port = "0",
      	handler = function()
      		return "named"
      	end,
      })
      print(named.hostname, named.port > 0)
      print(net.client.request(`localhost:{named.port}/`).body)
      named.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      localhost	true
      named
      """

  Scenario: A handler alone listens on port 3000 of the loopback address
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      -- a handler alone listens on 127.0.0.1 and port 3000, which this machine may be using already
      local ok, server = pcall(net.server.serve, function()
      	return "bare"
      end)
      local result
      if ok then
      	result = server.hostname == "127.0.0.1" and server.port == 3000 and net.client.request("127.0.0.1:3000/").body == "bare"
      	server.close()
      else
      	result = string.find(tostring(server), "failed to listen on port 3000", 1, true) ~= nil
      end
      print(result)
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is `true`

  Scenario: Closing a server frees its port at once, so a new server can listen on it
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local first = net.server.serve({
      	port = 0,
      	handler = function()
      		return "first"
      	end,
      })
      local port = first.port
      print(net.client.request(`127.0.0.1:{port}/`).body)
      print(first.close())
      local ok, err = pcall(net.client.request :: (string) -> unknown, `127.0.0.1:{port}/`)
      print(ok, (string.gsub(tostring(err), "after %d+ ms", "after <n> ms"):gsub("port %d+", "port <port>")))
      local again = net.server.serve({
      	port = port,
      	handler = function()
      		return "again"
      	end,
      })
      print(again.port == port, net.client.request(`127.0.0.1:{port}/`).body)
      print(again.close())
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      first
      true
      false	network request failed: Failed to connect to 127.0.0.1 port <port> after <n> ms: Could not connect to server
      true	again
      true
      """

  Scenario: A port that cannot be listened on is refused in Lute's words
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local function handler()
      	return ""
      end
      local first = net.server.serve({ port = 0, handler = handler })
      local function refused(config)
      	local ok, message = pcall(function()
      		return net.server.serve(config)
      	end)
      	print(ok, (string.gsub(tostring(message), "port %d+", "port <port>")))
      end
      refused({ port = first.port, handler = handler })
      refused({ port = 70000, handler = handler })
      refused({ port = -1, handler = handler })
      refused({ hostname = "256.1.1.1", port = 0, handler = handler })
      local config: net.Configuration = { port = first.port, handler = handler }
      local ok, message = pcall(net.server.serve, config)
      print(ok, (string.gsub(tostring(message), "port %d+", "port <port>")))
      first.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	./main.luau:8: failed to listen on port <port>, is it already in use? consider the reuseport option
      false	./main.luau:8: failed to listen on port <port>, is it already in use? consider the reuseport option
      false	./main.luau:8: failed to listen on port -1, is it already in use? consider the reuseport option
      false	./main.luau:8: failed to listen on port <port>, is it already in use? consider the reuseport option
      false	failed to listen on port <port>, is it already in use? consider the reuseport option
      """

  @lute-bug
  Scenario: Closing a server a second time answers false
    Lute's `close` looks the server up by its id, which `closeServer` leaves in the table with a null state, so a second
    call dereferences null and Lute dies of a segmentation fault with nothing printed
    (`.issues/lute/closing-a-server-twice-crashes.md`). neoc answers false, as its first call's `true` implies. This
    scenario is neoc's, and is not compared with Lute.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	port = 0,
      	handler = function()
      		return ""
      	end,
      })
      print(server.close())
      print(server.close())
      print(server.close())
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      true
      false
      false
      """

  @lute-bug
  Scenario: A handler that closes its own server stops it, and the run goes on
    Lute dies of a segmentation fault at the `close` (`.issues/lute/closing-a-server-in-its-handler-crashes.md`), with
    nothing printed. neoc closes the server and its connections, the one the handler is answering included, so the client
    may read a failure. This scenario is neoc's, and is not compared with Lute.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local closed
      local server: net.Server
      server = net.server.serve({
      	port = 0,
      	handler = function()
      		closed = server.close()
      		return "bye"
      	end,
      })
      -- the connection is closed with the server, so the answer may or may not have been written: the request is not checked
      pcall(net.client.request :: (string) -> unknown, `127.0.0.1:{server.port}/`)
      print(closed)
      print("the run goes on")
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      true
      the run goes on
      """

  Scenario: A server that asks for reuseport listens and answers as any other, and does not share its port with one that does not
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local a = net.server.serve({
      	port = 0,
      	reuseport = true,
      	handler = function()
      		return "a"
      	end,
      })
      print(net.client.request(`127.0.0.1:{a.port}/`).body)
      local config: net.Configuration = {
      	port = a.port,
      	handler = function()
      		return "b"
      	end,
      }
      local ok = pcall(net.server.serve, config)
      print("a server without reuseport on the same port:", ok)
      a.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      a
      a server without reuseport on the same port:	false
      """
