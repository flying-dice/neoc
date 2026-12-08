Feature: Talk over a WebSocket, from the client and from the server
  As a script author
  I want a server to take WebSocket connections and a client to make them
  So that messages go both ways, as text or as binary, until one side closes

  Reference: Lute v1.0.0 `lute/net/src/client_websocket.cpp` (libcurl) and `server.cpp` (uWebSockets):
  `client.websocket(url, { headers, onopen, onmessage, onclose, onerror })` waits until the connection is open and returns
  its handle (`send`, `close`); `server.serve({ handler, websocket = { open, message, close } })` accepts a connection
  the handler upgrades with `instance:upgrade(req)`. A string goes as a text message and a buffer as a binary one, and
  what arrives is a string or a buffer likewise. A callback runs on a thread of its own. `ws:close()` calls `onclose` at
  once, with `1000`, and an empty close frame reaches the server's `close` as `1005`. Each expected output is what the
  pinned macOS Lute prints for the same script (`scripts/lute.sh run main.luau`), the client and the server being in
  one script on port 0 of the loopback address. The scripts wait on the events they need (a `wait` that yields the
  scheduler until a flag is set), and print each side's log apart, since the two sides' callbacks may run in either
  order.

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

  Scenario: A client and a server exchange text and binary messages, and the server closes with a code and a reason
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
      local serverLog, clientLog = {}, {}
      local serverDone, clientDone = false, false
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		if instance:upgrade(req) then
      			return nil
      		end
      		return "http"
      	end,
      	websocket = {
      		open = function(ws)
      			table.insert(serverLog, "open " .. typeof(ws))
      		end,
      		message = function(ws, message)
      			if type(message) == "buffer" then
      				table.insert(serverLog, `binary {buffer.len(message)} first byte {buffer.readu8(message, 0)}`)
      				table.insert(serverLog, `sent {ws:send(message)}`)
      			elseif message == "bye" then
      				table.insert(serverLog, "text bye")
      				ws:close(4001, "see you")
      			else
      				table.insert(serverLog, "text " .. message)
      				table.insert(serverLog, `sent {ws:send("echo " .. message)}`)
      			end
      		end,
      		close = function(_, code, reason)
      			table.insert(serverLog, `close {code} [{reason}]`)
      			serverDone = true
      		end,
      	},
      })
      local sock: net.WebSocket
      sock = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {
      	onopen = function()
      		table.insert(clientLog, "open")
      		sock:send("hello")
      	end,
      	onmessage = function(message)
      		if type(message) == "buffer" then
      			table.insert(clientLog, `binary {buffer.len(message)}`)
      			sock:send("bye")
      		else
      			table.insert(clientLog, "text " .. message)
      			local bytes = buffer.create(2)
      			buffer.writeu8(bytes, 0, 7)
      			sock:send(bytes)
      		end
      	end,
      	onclose = function(code, reason)
      		table.insert(clientLog, `close {code} [{reason}]`)
      		clientDone = true
      	end,
      	onerror = function(message)
      		table.insert(clientLog, "error " .. message)
      	end,
      })
      print(typeof(sock), typeof(sock.send), typeof(sock.close))
      wait(function()
      	return serverDone and clientDone
      end)
      print("server:", table.concat(serverLog, "; "))
      print("client:", table.concat(clientLog, "; "))
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      WebSocketHandle	function	function
      server:	open ServerWebSocketHandle; text hello; sent 10; binary 2 first byte 7; sent 2; text bye; close 4001 [see you]
      client:	open; text echo hello; binary 2; close 4001 [see you]
      """

  Scenario: A message of megabytes, a buffer and text that is not ASCII come back as they went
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
      local text = string.rep("a", 1000000)
      local bytes = buffer.create(600000)
      buffer.fill(bytes, 0, 200)
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		instance:upgrade(req)
      		return nil
      	end,
      	websocket = {
      		message = function(ws, message)
      			ws:send(message)
      		end,
      	},
      })
      local got = {}
      local sock = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {
      	onmessage = function(message)
      		table.insert(got, if type(message) == "buffer" then `buffer {buffer.len(message)} {buffer.readu8(message, 599999)}` else `string {#message}`)
      	end,
      })
      sock:send(text)
      sock:send(bytes)
      sock:send("héllo")
      wait(function()
      	return #got == 3
      end)
      print(table.concat(got, "\n"))
      sock:close()
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      string 1000000
      buffer 600000 200
      string 6
      """

  Scenario: A subprotocol among the headers is offered to the server as it was written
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
      local seen: string?
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		seen = req.headers["sec-websocket-protocol"]
      		instance:upgrade(req)
      		return nil
      	end,
      	websocket = {},
      })
      local opened = false
      local sock = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {
      	headers = { ["Sec-WebSocket-Protocol"] = "chat, superchat", ["X-Extra"] = "1" },
      	onopen = function()
      		opened = true
      	end,
      })
      wait(function()
      	return opened
      end)
      print(seen)
      sock:close()
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `chat, superchat`

  Scenario: A client that closes calls onclose at once, and the server hears an empty close frame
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
      local log = {}
      local serverDone, clientDone = false, false
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		instance:upgrade(req)
      		return nil
      	end,
      	websocket = {
      		close = function(_, code, reason)
      			table.insert(log, `server close {code} [{reason}]`)
      			serverDone = true
      		end,
      	},
      })
      local sock = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {
      	onclose = function(code, reason)
      		table.insert(log, `client close {code} [{reason}]`)
      		clientDone = true
      	end,
      })
      sock:close()
      print(pcall(sock.close, sock))
      print(pcall(sock.send, sock, "late"))
      wait(function()
      	return serverDone and clientDone
      end)
      table.sort(log)
      print(table.concat(log, "\n"))
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      true
      false	Invalid or closed websocket
      client close 1000 []
      server close 1005 []
      """

  Scenario: What a server's send answers, and what its close does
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
      local log = {}
      local serverDone = false
      local first
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		instance:upgrade(req)
      		return nil
      	end,
      	websocket = {
      		open = function(ws)
      			first = ws
      		end,
      		message = function(ws, message)
      			table.insert(log, `same handle: {ws == first}`)
      			if message == "empty" then
      				table.insert(log, `empty sent {ws:send("")}`)
      			elseif message == "text" then
      				table.insert(log, `text sent {ws:send("hello")}`)
      			elseif message == "close" then
      				ws:close()
      				table.insert(log, `after close {ws:send("late")}`)
      				ws:close(1001)
      			end
      		end,
      		close = function(_, code, reason)
      			table.insert(log, `server close {code} [{reason}]`)
      			serverDone = true
      		end,
      	},
      })
      local received, clientDone = 0, false
      local sock: net.WebSocket
      sock = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {
      	onmessage = function(message)
      		received += 1
      		table.insert(log, `client got [{message}]`)
      	end,
      	onclose = function(code, reason)
      		table.insert(log, `client close {code} [{reason}]`)
      		clientDone = true
      	end,
      })
      for _, message in { "empty", "text" } do
      	sock:send(message)
      	local before = received
      	wait(function()
      		return received > before
      	end)
      end
      sock:send("close")
      wait(function()
      	return serverDone and clientDone
      end)
      print(table.concat(log, "\n"))
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      same handle: true
      empty sent 1
      client got []
      same handle: true
      text sent 5
      client got [hello]
      same handle: true
      after close 0
      server close 1000 []
      client close 1000 []
      """

  # untyped: the server sends a number: Lute's types refuse it, and the runtime takes it as its text
  @untyped
  Scenario: A number a server sends goes as its text
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local task = require("@lute/task")
      local log = {}
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		instance:upgrade(req)
      		return nil
      	end,
      	websocket = {
      		message = function(ws)
      			table.insert(log, `number sent {ws:send(12345)}`)
      		end,
      	},
      })
      local got
      local sock = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {
      	onmessage = function(message)
      		got = message
      	end,
      })
      sock:send("number")
      local deadline = os.clock() + 10
      while got == nil and os.clock() < deadline do
      	task.deferSelf()
      end
      print(log[1], got)
      sock:close()
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `number sent 5	12345`

  @lute-bug
  Scenario: A message the server sends from open reaches the client
    Lute's client never receives it, though the server's `send` answers the bytes queued
    (`.issues/lute/a-message-sent-in-open-never-reaches-a-lute-client.md`). neoc delivers it. This scenario is neoc's, and
    is not compared with Lute.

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
      local log = {}
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		instance:upgrade(req)
      		return nil
      	end,
      	websocket = {
      		open = function(ws)
      			table.insert(log, `sent {ws:send("welcome")}`)
      		end,
      	},
      })
      local sock = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {
      	onmessage = function(message)
      		table.insert(log, `received {message}`)
      	end,
      })
      wait(function()
      	return #log == 2
      end)
      table.sort(log)
      print(table.concat(log, "; "))
      sock:close()
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `received welcome; sent 7`

  @neoc-only
  Scenario: A ping is answered by the library and is no message
    The client is `@neoc/websocket`, which has `ping`; Lute's client has none. The server's `message` callback gets the text
    that follows the ping and nothing for the ping itself. This scenario is neoc's own, and is not compared with Lute.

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
      local websocket = require("@neoc/websocket")
      local log = {}
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		instance:upgrade(req)
      		return nil
      	end,
      	websocket = {
      		message = function(_, message)
      			table.insert(log, "message " .. tostring(message))
      		end,
      		close = function(_, code)
      			table.insert(log, `close {code}`)
      		end,
      	},
      })
      local ws = assert(websocket.connect(`ws://127.0.0.1:{server.port}/`))
      assert(ws:ping())
      assert(ws:send("after the ping"))
      wait(function()
      	return #log >= 1
      end)
      ws:close()
      wait(function()
      	return #log >= 2
      end)
      print(table.concat(log, "; "))
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task --allow @neoc/websocket main.luau
    Then it exits with status 0
    And stdout is `message after the ping; close 1000`

  @neoc-only
  Scenario: A text message that is not UTF-8 ends the connection with 1006 and is no message
    Both ends are neoc's: the client sends the bytes in a text frame as they are, as curl does for Lute, and the server's
    WebSocket layer refuses a text frame that is not UTF-8, so the script is told the connection broke (`1006`) and gets
    no message. uWebSockets closes with `1007` instead. This scenario is neoc's own, and is not compared with Lute.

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
      local log = {}
      local ended = false
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		instance:upgrade(req)
      		return nil
      	end,
      	websocket = {
      		open = function()
      			table.insert(log, "open")
      		end,
      		message = function(_, message)
      			table.insert(log, "message")
      		end,
      		close = function(_, code)
      			table.insert(log, `close {code}`)
      			ended = true
      		end,
      	},
      })
      local sock = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {})
      -- a string that is not UTF-8 goes in a text frame as it is
      sock:send("\255\254")
      wait(function()
      	return ended
      end)
      print(table.concat(log, "; "))
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `open; close 1006`

  @neoc-only
  Scenario: A server that goes away ends the client's connection with 1006
    Lute's `onerror` is called with curl's words (`Server returned nothing (no headers, no data)`) and neoc's with its
    WebSocket layer's, so this scenario shows that `onerror` runs and that `onclose` follows with `1006`, which both do
    (story 030 records the wording).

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
      local opened = false
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		instance:upgrade(req)
      		return nil
      	end,
      	websocket = {
      		open = function()
      			opened = true
      		end,
      	},
      })
      local log, done = {}, false
      local sock = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {
      	onerror = function()
      		table.insert(log, "error reported")
      	end,
      	onclose = function(code, reason)
      		table.insert(log, `close {code} [{reason}]`)
      		done = true
      	end,
      })
      -- a connection with no callbacks ends as quietly
      local quiet = net.client.websocket(`ws://127.0.0.1:{server.port}/`)
      wait(function()
      	return opened
      end)
      server.close()
      wait(function()
      	return done
      end)
      print(table.concat(log, "; "))
      print(pcall(sock.send, sock, "late"))
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      error reported; close 1006 []
      false	Invalid or closed websocket
      """

  @neoc-only
  Scenario: A WebSocket that cannot connect fails in neoc's words
    curl words these as `Could not connect to server`, `HTTP response code said error` and `URL using bad/illegal
    format or missing URL`; neoc's WebSocket layer words them as it does for any connection, so this scenario pins neoc's
    text and is not compared with Lute (story 030 records the difference).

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
      local server = net.server.serve({
      	port = 0,
      	handler = function()
      		return "no upgrade here"
      	end,
      	websocket = {},
      })
      local function failure(url)
      	local ok, message = pcall(net.client.websocket :: (string) -> unknown, url)
      	message = string.gsub(tostring(message), "port %d+", "port <port>")
      	-- the system words a refusal its own way (`Connection refused (os error 61)`, Winsock's `actively refused it`): it
      	-- must be a refusal, and is then written the same everywhere
      	if string.find(string.lower(message), "refused", 1, true) and string.find(tostring(message), "tcp connect error: ", 1, true) then
      		message = string.gsub(tostring(message), "tcp connect error: .*$", "tcp connect error: <refused>")
      	end
      	print(ok, message)
      end
      failure(`ws://127.0.0.1:{server.port}/`)
      local port = server.port
      server.close()
      failure(`ws://127.0.0.1:{port}/`)
      failure("not a url")
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	websocket connect failed: the server answered 200: no upgrade here
      false	websocket connect failed: tcp connect error: <refused>
      false	websocket connect failed: not a url: relative URL without a base
      """

  # `collectgarbage` is neoc's, beyond Lute (decision 038 of neoc's requirements): Lute v1.0.0 has none, so this cannot
  # be compared with Lute
  @neoc-only
  Scenario: A connection whose handle the script let go of still delivers what the server sends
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
      local peer: net.ServerWebSocket
      local server = net.server.serve({
      	port = 0,
      	handler = function(req, instance)
      		instance:upgrade(req)
      		return nil
      	end,
      	websocket = {
      		open = function(ws)
      			peer = ws
      		end,
      	},
      })
      local got = {}
      local ws = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {
      	onmessage = function(message)
      		table.insert(got, message)
      	end,
      })
      wait(function()
      	return peer ~= nil
      end)
      ws = nil
      collectgarbage()
      collectgarbage()
      peer:send("late greeting")
      wait(function()
      	return #got == 1
      end)
      print(got[1])
      peer:close()
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `late greeting`
