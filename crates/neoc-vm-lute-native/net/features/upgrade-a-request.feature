Feature: Upgrade a request in the handler, and only there
  As a script author
  I want the handler of a request to decide whether it becomes a WebSocket
  So that a server answers plain requests and WebSocket requests from one handler

  Reference: Lute v1.0.0 `lute/net/src/server.cpp`: a `GET` with a `Sec-WebSocket-Key` reaches the handler of a server
  that has a `websocket` table, and `instance:upgrade(req)` accepts it. That handler runs once, inside uWebSockets'
  upgrade callback, where a coroutine cannot yield: one that waits is let go of there and the request is answered `500`
  with `upgrade handler cannot yield`, unless it had accepted the upgrade first. Each expected output is what the pinned
  macOS Lute prints for the same script (`scripts/lute.sh run main.luau`).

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

  Scenario: An upgrade handler that waits is answered 500, one that accepted first is upgraded, a plain request is answered
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local task = require("@lute/task")
      local function wait(condition)
      	local deadline = os.clock() + 10
      	while not condition() do
      		assert(os.clock() < deadline, "timed out")
      		task.deferSelf()
      	end
      end
      local reached = {}
      local server: net.Server
      server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		if req.path == "/plain" then
      			return "plain"
      		elseif req.path == "/wait" then
      			local upgrading = req.headers["sec-websocket-key"] ~= nil
      			task.wait(0.01)
      			reached[if upgrading then "an upgrade" else "a plain request"] = true
      			return nil
      		elseif req.path == "/accept-then-wait" then
      			instance:upgrade(req)
      			task.wait(0.01)
      			reached["an accepted upgrade"] = true
      			return nil
      		end
      		return "other"
      	end,
      	websocket = {},
      })
      local headers = { ["Sec-WebSocket-Key"] = "dGhlIHNhbXBsZSBub25jZQ==", ["Sec-WebSocket-Version"] = "13" }
      local function answer(path, sent)
      	local r = net.client.request(`127.0.0.1:{server.port}{path}`, { headers = sent })
      	return r.status, r.body
      end
      print("a handler that waits", answer("/wait", headers))
      print("a handler that does not upgrade", answer("/plain", headers))
      print("a request without the key", answer("/wait"))
      local opened = false
      local sock = net.client.websocket(`ws://127.0.0.1:{server.port}/accept-then-wait`, {
      	onopen = function()
      		opened = true
      	end,
      })
      wait(function()
      	return opened
      end)
      print("an upgrade accepted before the wait is kept")
      sock:close()
      print(reached["an upgrade"], reached["a plain request"], reached["an accepted upgrade"])
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      a handler that waits	500	upgrade handler cannot yield
      a handler that does not upgrade	200	plain
      a request without the key	500	Handler must return a string or a response table
      an upgrade accepted before the wait is kept
      nil	true	nil
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: An upgrade after the handler answered is refused, and a handle is refused what is not a handle
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local task = require("@lute/task")
      local function wait(condition)
      	local deadline = os.clock() + 10
      	while not condition() do
      		assert(os.clock() < deadline, "timed out")
      		task.deferSelf()
      	end
      end
      local saved, light
      local serverHandle
      local server: net.Server
      server = net.server.serve({
      	port = 0,
      	handler = function(req, current)
      		saved = { req, current }
      		light = next(getmetatable(req))
      		if req.path == "/ws" then
      			current:upgrade(req)
      			return nil
      		elseif req.path == "/ws-via-server" then
      			server:upgrade(req)
      			return nil
      		end
      		return "answered"
      	end,
      	websocket = {
      		open = function(ws)
      			serverHandle = ws
      		end,
      	},
      })
      local headers = { ["Sec-WebSocket-Key"] = "dGhlIHNhbXBsZSBub25jZQ==", ["Sec-WebSocket-Version"] = "13" }
      net.client.request(`127.0.0.1:{server.port}/plain`, { headers = headers })
      print("a late upgrade", saved[2]:upgrade(saved[1]))
      print("a late upgrade through the server", server:upgrade(saved[1]))
      print("the key", typeof(light))
      local opened = false
      local ws = net.client.websocket(`ws://127.0.0.1:{server.port}/ws`, { onopen = function() opened = true end })
      wait(function()
      	return serverHandle ~= nil
      end)
      local function show(label, ...)
      	local ok, message = pcall(...)
      	print(label, ok, message)
      end
      show("server send newproxy", serverHandle.send, newproxy(), "x")
      show("server send light", serverHandle.send, light, "x")
      show("server close newproxy", serverHandle.close, newproxy())
      show("server close light", serverHandle.close, light)
      show("client send newproxy", ws.send, newproxy(), "x")
      show("client send light", ws.send, light, "x")
      show("client close newproxy", ws.close, newproxy())
      show("client close light", ws.close, light)
      ws:close()
      local viaServer = false
      local second = net.client.websocket(`ws://127.0.0.1:{server.port}/ws-via-server`, {
      	onopen = function()
      		viaServer = true
      	end,
      })
      wait(function()
      	return viaServer
      end)
      print("an upgrade through the server's own function opens")
      second:close()
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      a late upgrade	false
      a late upgrade through the server	false
      the key	userdata
      server send newproxy	true	0
      server send light	false	invalid argument #1 to 'ServerWebSocketHandle.send' (userdata expected, got userdata)
      server close newproxy	true	nil
      server close light	false	invalid argument #1 to 'ServerWebSocketHandle.close' (userdata expected, got userdata)
      client send newproxy	false	Invalid or closed websocket
      client send light	false	invalid argument #1 to 'WebSocketHandle.send' (userdata expected, got userdata)
      client close newproxy	false	Invalid websocket
      client close light	false	invalid argument #1 to 'WebSocketHandle.close' (userdata expected, got userdata)
      an upgrade through the server's own function opens
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: A WebSocket's callbacks are refused the wrong arguments in Lute's words
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local task = require("@lute/task")
      local function wait(condition)
      	local deadline = os.clock() + 10
      	while not condition() do
      		assert(os.clock() < deadline, "timed out")
      		task.deferSelf()
      	end
      end
      local seen = {}
      local done = false
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		instance:upgrade(req)
      		return nil
      	end,
      	websocket = {
      		message = function(ws)
      			local function show(label, ok, message)
      				table.insert(seen, `{label}: {ok} {message}`)
      			end
      			show("send a table", pcall(ws.send, ws, {}))
      			show("send nothing", pcall(ws.send, ws))
      			show("send two", pcall(ws.send, ws, "a", "b"))
      			show("send to a number", pcall(ws.send, 1, "a"))
      			show("close with a string code", pcall(ws.close, ws, "x"))
      			show("close with a large code", pcall(ws.close, ws, 70000))
      			show("close with a table reason", pcall(ws.close, ws, 1000, {}))
      			show("close a number", pcall(ws.close, 1))
      			done = true
      		end,
      	},
      })
      local sock = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {})
      sock:send("go")
      wait(function()
      	return done
      end)
      print(table.concat(seen, "\n"))
      local function show(label, ok, message)
      	print(label .. ":", ok, message)
      end
      show("client send a table", pcall(function()
      	sock:send({})
      end))
      show("client send two", pcall(function()
      	sock:send("a", "b")
      end))
      show("client send nothing", pcall(function()
      	sock.send(sock)
      end))
      show("client send to a number", pcall(function()
      	sock.send(1, "a")
      end))
      show("client close a number", pcall(function()
      	sock.close(1)
      end))
      sock:close()
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      send a table: false invalid argument #2 to 'ServerWebSocketHandle.send' (string or buffer expected, got table)
      send nothing: false websocket send expects exactly 1 payload argument
      send two: false websocket send expects exactly 1 payload argument
      send to a number: false invalid argument #1 to 'ServerWebSocketHandle.send' (userdata expected, got number)
      close with a string code: false invalid argument #2 to 'ServerWebSocketHandle.close' (number expected, got string)
      close with a large code: false invalid websocket close code 70000
      close with a table reason: false invalid argument #3 to 'ServerWebSocketHandle.close' (string expected, got table)
      close a number: false invalid argument #1 to 'ServerWebSocketHandle.close' (userdata expected, got number)
      client send a table:	false	./main.luau:45: invalid argument #2 to 'WebSocketHandle.send' (string or buffer expected, got table)
      client send two:	false	./main.luau:48: websocket send expects exactly 1 payload argument
      client send nothing:	false	./main.luau:51: websocket send expects exactly 1 payload argument
      client send to a number:	false	./main.luau:54: invalid argument #1 to 'WebSocketHandle.send' (userdata expected, got number)
      client close a number:	false	./main.luau:57: invalid argument #1 to 'WebSocketHandle.close' (userdata expected, got number)
      """
