Feature: Follow a redirect as curl does
  As a script author
  I want a request to follow the redirects the server answers with
  So that I get the page a link leads to, and a loop does not hold the script

  Reference: Lute v1.0.0 `lute/net/src/client.cpp` sets `CURLOPT_FOLLOWLOCATION`, so curl follows a `301`, `302`, `303`,
  `307` or `308` that has a `Location` (up to 30 of them: `Maximum (30) redirects followed`), and `CURLOPT_CUSTOMREQUEST`
  for a method other than `GET`, which curl sends on every hop. A `301`, `302` or `303` drops the body (the hop is a
  `POST` still, with none), a `307` or `308` keeps it; a hop to another origin drops `Authorization` and `Cookie`. Each
  expected output is what the pinned macOS Lute prints for the same script (`scripts/lute.sh run main.luau`).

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

  Scenario: Each status that redirects is followed, and the body and the method go as curl sends them
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local seen = {}
      local server: net.Server
      server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		table.insert(seen, req.method .. " " .. req.path .. " [" .. req.body .. "]")
      		local p = req.path
      		local base = `http://127.0.0.1:{server.port}`
      		if p == "/r301" then
      			return { status = 301, headers = { Location = "/final" } }
      		elseif p == "/r302" then
      			return { status = 302, headers = { Location = base .. "/final" } }
      		elseif p == "/r303" then
      			return { status = 303, headers = { Location = "final" } }
      		elseif p == "/r307" then
      			return { status = 307, headers = { Location = "/final" } }
      		elseif p == "/r308" then
      			return { status = 308, headers = { Location = "/final" } }
      		elseif p == "/nolocation" then
      			return { status = 302 }
      		elseif p == "/not-a-redirect" then
      			return { status = 200, headers = { Location = "/final" }, body = "stays" }
      		end
      		return "final"
      	end,
      })
      local base = `127.0.0.1:{server.port}`
      for _, path in { "/r301", "/r302", "/r303", "/r307", "/r308" } do
      	seen = {}
      	local r = net.client.request(base .. path, { method = "POST", body = "payload" })
      	print(path, r.status, r.body, table.concat(seen, " | "))
      end
      seen = {}
      local r = net.client.request(base .. "/r301")
      print("a GET", r.status, r.body, table.concat(seen, " | "))
      seen = {}
      r = net.client.request(base .. "/r307", { method = "PUT", body = "x" })
      print("a PUT", r.status, r.body, table.concat(seen, " | "))
      seen = {}
      r = net.client.request(base .. "/r301", { method = "DELETE" })
      print("a DELETE", r.status, r.body, table.concat(seen, " | "))
      seen = {}
      r = net.client.request(base .. "/nolocation")
      print("no Location", r.status, r.ok, #seen)
      r = net.client.request(base .. "/not-a-redirect")
      print("a 200 with one", r.status, r.body)
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      /r301	200	final	POST /r301 [payload] | POST /final []
      /r302	200	final	POST /r302 [payload] | POST /final []
      /r303	200	final	POST /r303 [payload] | POST /final []
      /r307	200	final	POST /r307 [payload] | POST /final [payload]
      /r308	200	final	POST /r308 [payload] | POST /final [payload]
      a GET	200	final	GET /r301 [] | GET /final []
      a PUT	200	final	PUT /r307 [x] | PUT /final [x]
      a DELETE	200	final	DELETE /r301 [] | DELETE /final []
      no Location	302	false	1
      a 200 with one	200	stays
      """

  Scenario: A chain that never ends is given up after 30 redirects
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local count = 0
      local server: net.Server
      server = net.server.serve({
      	port = 0,
      	handler = function()
      		count += 1
      		return { status = 302, headers = { Location = "/again" } }
      	end,
      })
      print(pcall(net.client.request :: (string) -> unknown, `127.0.0.1:{server.port}/again`))
      print(count)
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	network request failed: Maximum (30) redirects followed
      31
      """

  Scenario: A hop to another origin leaves the credentials behind and keeps the script's own headers
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local seenA: net.ReceivedRequest, seenB: net.ReceivedRequest
      local b = net.server.serve({
      	port = 0,
      	handler = function(req)
      		seenB = req
      		return "b"
      	end,
      })
      local a = net.server.serve({
      	port = 0,
      	handler = function(req)
      		if req.path == "/same" then
      			return { status = 302, headers = { Location = "/landed" } }
      		elseif req.path == "/landed" then
      			seenA = req
      			return "a"
      		end
      		return { status = 302, headers = { Location = `http://127.0.0.1:{b.port}/landed` } }
      	end,
      })
      local function names(headers: { [string]: string })
      	local found: { string } = {}
      	for name in headers do
      		if name ~= "host" and name ~= "content-length" then
      			table.insert(found, name)
      		end
      	end
      	table.sort(found)
      	return table.concat(found, ",")
      end
      local sent = { Authorization = "Bearer x", Cookie = "a=b", ["X-Keep"] = "k" }
      net.client.request(`127.0.0.1:{a.port}/same`, { headers = sent })
      print("same origin", seenA.path, names(seenA.headers))
      net.client.request(`127.0.0.1:{a.port}/other`, { headers = sent })
      print("another origin", seenB.path, (string.gsub(names(seenB.headers), "origin,", "")))
      a.close()
      b.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      same origin	/landed	accept,authorization,cookie,x-keep
      another origin	/landed	accept,x-keep
      """

  @neoc-only
  Scenario: A Location that cannot be followed fails the request in neoc's words
    curl words these as `Protocol "ftp" not supported` and `URL using bad/illegal format or missing URL`; neoc's HTTP
    layer words them as it does for any request, so this scenario pins neoc's text and is not compared with Lute (story 030
    records the difference).

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		if req.path == "/ftp" then
      			return { status = 302, headers = { Location = "ftp://example.invalid/x" } }
      		elseif req.path == "/broken" then
      			return { status = 301, headers = { Location = "http://[" } }
      		end
      		return { status = 302, headers = { Location = "\255\254" } }
      	end,
      })
      for _, path in { "/ftp", "/broken", "/bytes" } do
      	local ok, message = pcall(net.client.request :: (string) -> unknown, `127.0.0.1:{server.port}{path}`)
      	print(ok, (string.gsub(tostring(message), "port %d+", "port <port>")))
      end
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	network request failed: the 302 response's Location is a ftp: URL; only http:// and https:// redirects are followed
      false	network request failed: the 301 response's Location is not a valid URL: invalid IPv6 address
      false	network request failed: the 302 response's Location is not valid UTF-8
      """
