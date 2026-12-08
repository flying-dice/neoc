Feature: Answer a request with what the handler returns
  As a script author
  I want the handler's return value to be the response
  So that a string, a response table or a failure each reaches the client as Lute's server sends it

  Reference: Lute v1.0.0 `lute/net/src/server.cpp` `handleResponse` and `finishHttpYield`: a string is a `200` of
  `Content-Type: text/html`; a table gives `status` (200 unless it says otherwise; a status that is not one of the eight
  Lute names is sent with the reason `Status`), `headers` (the entries whose key and value are strings or numbers) and
  `body`; anything else is a `500` with `Handler must return a string or a response table`, and a handler that raises is
  a `500` with `Server error: ` and the error. A handler may wait (`task.wait`): the request is answered when it ends.
  Each expected output is what the pinned macOS Lute prints for the same script (`scripts/lute.sh run main.luau`). The
  scripts lower-case the header names they print: neoc names a response's headers in lower case where Lute's curl keeps
  the server's case (story 030).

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

  # untyped: the handler returns values of the wrong type, to see how they are answered
  @untyped
  Scenario: A string, a table, a number and a handler that waits are answered as the handler returned them
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	hostname = "127.0.0.1",
      	port = 0,
      	handler = function(req)
      		local p = req.path
      		if p == "/string" then
      			return "just text"
      		elseif p == "/number" then
      			return 42
      		elseif p == "/table" then
      			return { status = 201, body = "made", headers = { ["X-One"] = "1", ["X-Two"] = 2, ["X-Skip"] = true } }
      		elseif p == "/teapot" then
      			return { status = 418, body = "tea" }
      		elseif p == "/empty" then
      			return {}
      		elseif p == "/nobody" then
      			return { status = 204 }
      		elseif p == "/missing" then
      			return { status = 404, body = "gone" }
      		elseif p == "/num-body" then
      			return { body = 12 }
      		elseif p == "/status-str" then
      			return { status = "201", body = "s" }
      		elseif p == "/wait" then
      			require("@lute/task").wait(0.01)
      			return "waited"
      		end
      		return "other"
      	end,
      })
      local function show(path)
      	local r = net.client.request(`127.0.0.1:{server.port}{path}`)
      	local h = {}
      	for k, v in r.headers do
      		k = k:lower()
      		if k == "x-one" or k == "x-two" or k == "content-type" then
      			table.insert(h, k .. "=" .. v)
      		end
      	end
      	table.sort(h)
      	print(path, r.status, r.ok, r.body, if #h > 0 then table.concat(h, ",") else "-")
      end
      for _, p in { "/string", "/number", "/table", "/teapot", "/empty", "/nobody", "/missing", "/num-body", "/status-str", "/wait", "/other" } do
      	show(p)
      end
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      /string	200	true	just text	content-type=text/html
      /number	200	true	42	content-type=text/html
      /table	201	true	made	x-one=1,x-two=2
      /teapot	418	false	tea	-
      /empty	200	true		-
      /nobody	204	true		-
      /missing	404	false	gone	-
      /num-body	200	true	12	-
      /status-str	201	true	s	-
      /wait	200	true	waited	content-type=text/html
      /other	200	true	other	content-type=text/html
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: A handler that raises, or returns what is no response, is answered 500
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		local p = req.path
      		if p == "/raise" then
      			error("boom", 0)
      		elseif p == "/raise-table" then
      			error({ code = 1 })
      		elseif p == "/raise-nothing" then
      			error()
      		elseif p == "/nil" then
      			return nil
      		elseif p == "/bool" then
      			return true
      		end
      		return "other"
      	end,
      })
      for _, p in { "/raise", "/raise-table", "/raise-nothing", "/nil", "/bool", "/other" } do
      	local r = net.client.request(`127.0.0.1:{server.port}{p}`)
      	print(p, r.status, r.ok, r.body)
      end
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      /raise	500	false	Server error: boom
      /raise-table	500	false	Server error: Server error
      /raise-nothing	500	false	Server error: Server error
      /nil	500	false	Handler must return a string or a response table
      /bool	500	false	Handler must return a string or a response table
      /other	200	true	other
      """

  Scenario: A string result, an error and a header value end at a NUL, as Lute copies them
    Lute copies these as C strings (`std::string s = lua_tostring(...)`), and a table's `body` with its
    length, so a NUL ends the first three and not the body of a table.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		if req.path == "/str" then
      			return "a\0b"
      		elseif req.path == "/tab" then
      			return { body = "a\0b" }
      		elseif req.path == "/hdr" then
      			return { body = "h", headers = { ["X-A"] = "v\0w" } }
      		elseif req.path == "/err" then
      			error("e\0f", 0)
      		end
      		return ""
      	end,
      })
      local function hex(s)
      	return (string.gsub(s, ".", function(c)
      		return string.format("%02x", string.byte(c))
      	end))
      end
      print(hex(net.client.request(`127.0.0.1:{server.port}/str`).body))
      print(hex(net.client.request(`127.0.0.1:{server.port}/tab`).body))
      print(hex(net.client.request(`127.0.0.1:{server.port}/err`).body))
      local r = net.client.request(`127.0.0.1:{server.port}/hdr`)
      for k, v in r.headers do
      	if k:lower() == "x-a" then
      		print(hex(v))
      	end
      end
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      61
      610062
      536572766572206572726f723a2065
      76
      """

  Scenario: A server with a WebSocket and no handler answers a plain request 404, and accepts the WebSocket
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local task = require("@lute/task")
      local opened, closed = false, nil
      local server = net.server.serve({
      	port = 0,
      	websocket = {
      		open = function()
      			opened = true
      		end,
      		close = function(_, code)
      			closed = code
      		end,
      	},
      })
      local r = net.client.request(`127.0.0.1:{server.port}/`)
      print(r.status, r.ok, r.body)
      local ws = net.client.websocket(`ws://127.0.0.1:{server.port}/`, {})
      while not opened do
      	task.deferSelf()
      end
      print("a websocket is accepted with no handler")
      ws:send("no message callback to take it")
      ws:close()
      while closed == nil do
      	task.deferSelf()
      end
      print("the server's close callback ran with", closed)
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      404	false	No handler configured
      a websocket is accepted with no handler
      the server's close callback ran with	1005
      """

  @neoc-only
  Scenario: A status HTTP cannot carry is answered 500
    Lute writes the status line as it was given, whatever the number: its own client cannot read `0`, `99` or `1000`
    (`Invalid status line`) and takes `70000` for `700`. neoc answers `500` to a status outside 100-999, keeping the body; a
    status it can send is sent as it is. This scenario is neoc's own, and is not compared with Lute.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		return { status = tonumber(string.sub(req.path, 2)), body = "b" }
      	end,
      })
      for _, status in { "99", "100", "200.7", "600", "999", "1000", "0", "-1", "70000" } do
      	local r = net.client.request(`127.0.0.1:{server.port}/{status}`)
      	print(status, r.status, r.body)
      end
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      99	500	b
      100	500	
      200.7	200	b
      600	600	b
      999	999	b
      1000	500	b
      0	500	b
      -1	500	b
      70000	500	b
      """

  @neoc-only
  Scenario: A handler whose thread was closed leaves its request answered 500
    A script can close the thread a suspended handler runs on (`coroutine.running()` and `coroutine.close`). neoc answers the
    request `500 Server error` once the collector has let go of the responder the thread held (the scenario keeps the
    collector busy); whether Lute answers it was not checked. This scenario is neoc's own, and is
    not compared with Lute.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local task = require("@lute/task")
      local server = net.server.serve({
      	port = 0,
      	handler = function()
      		-- the handler's own thread is closed while it waits, so it never answers
      		local thread = coroutine.running()
      		task.defer(function()
      			coroutine.close(thread)
      		end)
      		task.wait(60)
      		return "never"
      	end,
      })
      -- the request is answered once the collector lets go of what the closed thread held: keep it busy meanwhile
      local answered = false
      task.spawn(function()
      	local garbage = {}
      	local i = 0
      	while not answered do
      		i += 1
      		garbage[i % 100] = { i, tostring(i) }
      		if i % 1000 == 0 then
      			task.wait(0.001)
      		end
      	end
      end)
      local r = net.client.request(`127.0.0.1:{server.port}/`)
      answered = true
      print(r.status, r.ok, r.body)
      server.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `500	false	Server error`

  # untyped: the handler returns header names and values of the wrong type, to see them skipped
  @lute-bug
  @untyped
  Scenario: A response header whose name is a number is sent under that number's text
    Lute aborts the whole run on it: it reads each header's name with `lua_tostring` between `lua_next` calls, which
    turns the number key into a string in place (`.issues/lute/a-numeric-header-name-breaks-lute.md`). neoc takes the key as
    `lua_isstring` says it may be taken and sends the header named `3`. This scenario is neoc's, and is not compared with
    Lute.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	port = 0,
      	handler = function()
      		return { body = "h", headers = { ["X-A"] = "v", [3] = "skipped", ["X-N"] = 7 } }
      	end,
      })
      local r = net.client.request(`127.0.0.1:{server.port}/`)
      local names = {}
      for k, v in r.headers do
      	k = k:lower()
      	if k == "x-a" or k == "x-n" or k == "3" then
      		table.insert(names, k .. "=" .. v)
      	end
      end
      table.sort(names)
      print(table.concat(names, ","))
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is `3=skipped,x-a=v,x-n=7`
