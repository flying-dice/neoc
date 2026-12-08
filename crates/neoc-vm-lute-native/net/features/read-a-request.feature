Feature: Read the request a handler is given
  As a script author
  I want the handler of a server to get the request as a table of what the client sent
  So that I can route on its method and path and read its query, headers and body

  Reference: Lute v1.0.0 `lute/net/src/server.cpp` (`pushRequestTable`, `parseQuery`, `parseHeaders`) on uWebSockets:
  `request` is `{ method, path, query, headers, body }`; the method is in capitals, the path is the target without its
  query, header names are in lower case, and the body is the whole body as a string. Each expected output is what the
  pinned macOS Lute prints for the same script (`scripts/lute.sh run main.luau`), each script sending its requests to
  the server it started on port 0 of the loopback address.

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

  Scenario: The handler gets a table of the method, path, query, headers and body
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local seen: net.ReceivedRequest
      local server = net.server.serve({
      	hostname = "127.0.0.1",
      	port = 0,
      	handler = function(req)
      		seen = req
      		return "ok"
      	end,
      })
      local base = `127.0.0.1:{server.port}`
      net.client.request(base .. "/a/b?x=1&y=two%20words&novalue")
      local keys = {}
      for key in (seen :: { [string]: unknown }) do
      	table.insert(keys, key)
      end
      table.sort(keys)
      print(table.concat(keys, ","))
      print(seen.method, seen.path, #seen.body, typeof(seen.query), typeof(seen.headers))
      local headers = {}
      for name in seen.headers do
      	table.insert(headers, name)
      end
      table.sort(headers)
      print(table.concat(headers, ","), seen.headers.accept)
      net.client.request(base .. "/long/path/with/many/parts/")
      print(seen.path)
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      body,headers,method,path,query
      GET	/a/b	0	table	table
      accept,host	*/*
      /long/path/with/many/parts/
      """

  Scenario: A request with a body and a method of the script's choosing is read as it was sent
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
      net.client.request(base .. "/put", { method = "PUT", body = "data", headers = { ["X-Custom"] = "v", Accept = "text/plain" } })
      print(seen.method, seen.path, seen.body, seen.headers["x-custom"], seen.headers.accept)
      print(seen.headers["content-type"], seen.headers["content-length"])
      net.client.request(base .. "/delete", { method = "DELETE" })
      print(seen.method, #seen.body)
      net.client.request(base .. "/lower", { method = "patch", body = "x" })
      print(seen.method)
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      PUT	/put	data	v	text/plain
      application/x-www-form-urlencoded	4
      DELETE	0
      PATCH
      """

  Scenario: The query is decoded as uWebSockets decodes it, bytes that are not hex digits included
    A key keeps the first value it was given, a pair with no `=` is dropped, `+` is a space, `%xx` is its byte, and a
    `%` with fewer than two characters after it gives an empty value. Where the two characters are not hex digits, the
    byte is what uWebSockets' arithmetic makes of them (`%zz` is `s`), which the scenario prints in hex.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local server = net.server.serve({
      	port = 0,
      	handler = function(req)
      		local out = {}
      		local keys = {}
      		for key in req.query do
      			table.insert(keys, key)
      		end
      		table.sort(keys)
      		for _, key in keys do
      			local hex = {}
      			for i = 1, #req.query[key] do
      				table.insert(hex, string.format("%02x", string.byte(req.query[key], i)))
      			end
      			local shown = if string.match(req.query[key], "^[%w ]*$") then req.query[key] else "?"
      			table.insert(out, `{key}=[{shown}] <{table.concat(hex, " ")}>`)
      		end
      		return `{req.path} {#keys}\n{table.concat(out, "\n")}`
      	end,
      })
      local function get(target: string)
      	print("GET " .. target)
      	print(net.client.request(`127.0.0.1:{server.port}{target}`).body)
      end
      get("/plain/path")
      get("/p%20q?a=1&b=two%20words&c=a+b&d=%41%42")
      get("/?a=1&a=2&=empty&novalue&e=")
      get("/?short=x%4&bare=x%&ok=%41&end=%41%")
      get("/?lower=%7a%7A&gg=%gg&zz=%zz&ZZ=%ZZ&bang=%!!&at=%@@&tilde=%~~&colon=%0:")
      server.close()
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      GET /plain/path
      /plain/path 0

      GET /p%20q?a=1&b=two%20words&c=a+b&d=%41%42
      /p%20q 4
      a=[1] <31>
      b=[two words] <74 77 6f 20 77 6f 72 64 73>
      c=[a b] <61 20 62>
      d=[AB] <41 42>
      GET /?a=1&a=2&=empty&novalue&e=
      / 3
      =[] <>
      a=[1] <31>
      e=[] <>
      GET /?short=x%4&bare=x%&ok=%41&end=%41%
      / 4
      bare=[] <>
      end=[] <>
      ok=[A] <41>
      short=[] <>
      GET /?lower=%7a%7A&gg=%gg&zz=%zz&ZZ=%ZZ&bang=%!!&at=%@@&tilde=%~~&colon=%0:
      / 8
      ZZ=[3] <33>
      at=[?] <99>
      bang=[?] <01>
      colon=[?] <03>
      gg=[?] <10>
      lower=[zz] <7a 7a>
      tilde=[?] <b7>
      zz=[s] <73>
      """
