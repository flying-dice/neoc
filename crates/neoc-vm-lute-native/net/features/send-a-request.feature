Feature: Send a request and read the response
  As a script author
  I want request to wait for the whole response and give me its status, headers and body
  So that a script can talk to an HTTP server in one call

  Reference: Lute v1.0.0 `lute/net/src/client.cpp` (libcurl): `request(url, metadata?)` returns `{ body, headers, status, ok }`
  once the response has arrived, and raises `network request failed: <curl's error>` when there is none. As curl does for
  Lute: a URL without a scheme is `http://`; `Accept: */*` goes unless the script sends its own; a body goes as
  `CURLOPT_POSTFIELDS` sends it, so a `GET` that has one is a `POST` with `Content-Type:
  application/x-www-form-urlencoded` unless the script sets another; a method other than `GET` is sent as it was written
  (the server reads it in capitals); `headers` are the entries whose name and value are strings or numbers. Each
  expected output is what the pinned macOS Lute prints for the same script (`scripts/lute.sh run main.luau`), the
  requests going to a server the script starts on port 0 of the loopback address. The scripts lower-case the header names
  they print: neoc names a response's headers in lower case where curl keeps the server's case (story 030).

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

  Scenario: The response is a table of the body, headers, status and ok
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		if req.path == "/gone" then
      			return { status = 404, body = "not here", headers = { ["X-Why"] = "never was" } }
      		elseif req.path == "/broken" then
      			return { status = 500, body = "oops" }
      		end
      		return { status = 200, body = "fine", headers = { ["X-Why"] = "ok" } }
      	end,
      })
      for _, path in { "/fine", "/gone", "/broken" } do
      	local r = net.client.request(`127.0.0.1:{server.port}{path}`)
      	local keys = {}
      	for key in (r :: { [string]: unknown }) do
      		table.insert(keys, key)
      	end
      	table.sort(keys)
      	local why
      	for name, value in r.headers do
      		if name:lower() == "x-why" then
      			why = value
      		end
      	end
      	print(path, table.concat(keys, ","), r.status, r.ok, r.body, why, typeof(r.headers))
      end
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      /fine	body,headers,ok,status	200	true	fine	ok	table
      /gone	body,headers,ok,status	404	false	not here	never was	table
      /broken	body,headers,ok,status	500	false	oops	nil	table
      """

  Scenario: What the script sets is what the server reads, with the defaults curl adds
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local seen: net.ReceivedRequest
      local server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		seen = req
      		return "ok"
      	end,
      })
      local base = `127.0.0.1:{server.port}`
      local function sent(label, url, metadata)
      	net.client.request(url, metadata)
      	local headers = {}
      	for name, value in seen.headers do
      		-- neoc sends `Content-Length: 0` with a POST or PUT that has no body, where curl sends none (story 030)
      		if name ~= "host" and not (name == "content-length" and #seen.body == 0) then
      			table.insert(headers, `{name}={value}`)
      		end
      	end
      	table.sort(headers)
      	print(label, seen.method, seen.path, #seen.body, table.concat(headers, ";"))
      end
      sent("plain", base .. "/plain")
      sent("with scheme", "http://" .. base .. "/scheme")
      sent("not strings", base .. "/skip", { headers = { ["X-Skip"] = true, ["X-Table"] = {}, ["X-Keep"] = "1" } })
      sent("accept", base .. "/accept", { headers = { Accept = "text/plain" } })
      sent("lower accept", base .. "/lower", { headers = { accept = "text/csv" } })
      sent("body", base .. "/body", { body = "forced" })
      sent("typed body", base .. "/typed", { method = "POST", body = "a,b", headers = { ["Content-Type"] = "text/csv" } })
      sent("custom", base .. "/custom", { method = "PUT", headers = { ["X-One"] = "1", ["X-Two"] = 2 } })
      sent("number header value", base .. "/number", { headers = { ["X-Three"] = 3 } })
      sent("empty body", base .. "/empty", { method = "POST", body = "" })
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      plain	GET	/plain	0	accept=*/*
      with scheme	GET	/scheme	0	accept=*/*
      not strings	GET	/skip	0	accept=*/*;x-keep=1
      accept	GET	/accept	0	accept=text/plain
      lower accept	GET	/lower	0	accept=text/csv
      body	POST	/body	6	accept=*/*;content-length=6;content-type=application/x-www-form-urlencoded
      typed body	POST	/typed	3	accept=*/*;content-length=3;content-type=text/csv
      custom	PUT	/custom	0	accept=*/*;x-one=1;x-two=2
      number header value	GET	/number	0	accept=*/*;x-three=3
      empty body	POST	/empty	0	accept=*/*
      """

  # untyped: it sends metadata of the wrong type: Lute's types refuse it, and the runtime reads or skips it
  @untyped
  Scenario: Metadata of the wrong type is read as its text or left out
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local seen: net.ReceivedRequest
      local server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		seen = req
      		return "ok"
      	end,
      })
      local base = `127.0.0.1:{server.port}`
      local function sent(label, url, metadata)
      	net.client.request(url, metadata)
      	local headers = {}
      	for name, value in seen.headers do
      		if name ~= "host" and not (name == "content-length" and #seen.body == 0) then
      			table.insert(headers, `{name}={value}`)
      		end
      	end
      	table.sort(headers)
      	print(label, seen.method, seen.path, #seen.body, table.concat(headers, ";"))
      end
      sent("number body", base .. "/numbody", { body = 12 })
      sent("metadata that is no table", base .. "/notable", "text")
      sent("fields of the wrong type", base .. "/wrong", { method = {}, body = {}, headers = "x" })
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      number body	POST	/numbody	2	accept=*/*;content-length=2;content-type=application/x-www-form-urlencoded
      metadata that is no table	GET	/notable	0	accept=*/*
      fields of the wrong type	GET	/wrong	0	accept=*/*
      """

  Scenario: A body of megabytes goes out and comes back whole
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		if req.path == "/size" then
      			return tostring(#req.body)
      		end
      		return string.rep("b", 2000000)
      	end,
      })
      local base = `127.0.0.1:{server.port}`
      print(net.client.request(base .. "/size", { method = "POST", body = string.rep("a", 3000000) }).body)
      local down = net.client.request(base .. "/down")
      print(#down.body, down.status)
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      3000000
      2000000	200
      """

  Scenario: A connection that cannot be made is reported as curl words it, with its host and port
    The milliseconds a refused connection took differ from run to run, so the script prints the shape of the
    message (story 030). The name that does not resolve is under `.invalid`, which no resolver answers.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	port = 0,
      	handler = function()
      		return ""
      	end,
      })
      local port = server.port
      server.close()
      local function failure(url)
      	local ok, message = pcall(net.client.request :: (string) -> unknown, url)
      	message = string.gsub(tostring(message), "after %d+ ms", "after <n> ms")
      	message = string.gsub(tostring(message), "port %d+", "port <port>")
      	print(ok, message)
      end
      failure(`http://127.0.0.1:{port}/`)
      failure(`localhost:{port}/path`)
      failure(`127.0.0.1:{port}`)
      failure(`[::1]:{port}/`)
      failure("http://nothere.invalid/")
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	network request failed: Failed to connect to 127.0.0.1 port <port> after <n> ms: Could not connect to server
      false	network request failed: Failed to connect to localhost port <port> after <n> ms: Could not connect to server
      false	network request failed: Failed to connect to 127.0.0.1 port <port> after <n> ms: Could not connect to server
      false	network request failed: Failed to connect to ::1 port <port> after <n> ms: Could not connect to server
      false	network request failed: Could not resolve host: nothere.invalid
      """

  # untyped: it sends a header with a number for a name, to see it skipped
  @lute-bug
  @untyped
  Scenario: A request header whose name is a number is sent under that number's text
    Lute's client hangs on it: it reads each header's name with `lua_tostring` between `lua_next` calls, which turns the
    number key into a string in place (`.issues/lute/a-numeric-header-name-breaks-lute.md`). neoc takes the key as `lua_isstring`
    says it may be taken. This scenario is neoc's, and is not compared with Lute.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local seen: net.ReceivedRequest
      local server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		seen = req
      		return "ok"
      	end,
      })
      net.client.request(`127.0.0.1:{server.port}/`, { headers = { [5] = "five", ["X-Name"] = "n" } })
      print(seen.headers["5"], seen.headers["x-name"])
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is `five	n`
