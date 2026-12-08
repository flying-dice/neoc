Feature: Choose the hosts that skip the proxy
  As someone running a script behind a proxy
  I want no_proxy to name the hosts that are reached directly
  So that a script reaches my own machine and my network without the proxy

  Reference: Lute v1.0.0 `lute/net/src/client.cpp` (libcurl): `no_proxy` (or `NO_PROXY`) is a list of hosts, separated by
  commas, that are reached without the proxy `http_proxy` names: `*` alone is every host; a name covers itself
  and its subdomains; an address covers itself, or an address range when written `address/bits`. Each line below is
  what the pinned macOS Lute prints for the same script: every request is aimed at a proxy nobody listens on, so one that
  is reached directly is told apart by what it got (the answer of a server on loopback, or the failure that names the
  host and port asked for, not the proxy's). Nothing is sent beyond the loopback address: the names end in `.invalid`,
  which no resolver answers.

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

  Scenario: Each entry of no_proxy leaves out the hosts it covers
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local process = require("@lute/process")
      local origin = net.server.serve({
      	port = 0,
      	handler = function()
      		return "direct"
      	end,
      })
      local function closedPort()
      	local server = net.server.serve({
      		port = 0,
      		handler = function()
      			return ""
      		end,
      	})
      	local port = server.port
      	server.close()
      	return port
      end
      local proxyPort, quietPort = closedPort(), closedPort()
      for _, name in { "http_proxy", "HTTP_PROXY", "https_proxy", "all_proxy", "ALL_PROXY", "no_proxy", "NO_PROXY" } do
      	process.env[name] = nil
      end
      -- every request would go to a proxy nobody listens on, unless no_proxy leaves its host out
      process.env.http_proxy = `http://127.0.0.1:{proxyPort}`
      local function direct(url, host, port, list)
      	process.env.no_proxy = list
      	local ok, result = pcall(net.client.request :: (string) -> net.Response, url)
      	if ok then
      		return (result :: net.Response).body == "direct"
      	end
      	return string.find(tostring(result), `Could not resolve host: {host}`, 1, true) ~= nil
      		or string.find(tostring(result), `Failed to connect to {host} port {port} `, 1, true) ~= nil
      end
      local function row(label, url, host, port, ...)
      	local out = {}
      	for _, list in { ... } do
      		table.insert(out, `{list == "" and "(none)" or list}={direct(url, host, port, if list == "" then nil else list)}`)
      	end
      	print(label, table.concat(out, " "))
      end
      row("an address", `http://127.0.0.1:{origin.port}/`, "127.0.0.1", origin.port, "", "127.0.0.1", "127.0.0.2", "*", "localhost,*", "10.0.0.0/8", "127.0.0.0/8", "127.0.0.1/32", "10.0.0.0/abc", "127.0.0.0/33", "127.0.0.1 other", "other 127.0.0.1", "127.0.0.1other", "127.0.0.2 127.0.0.1", "other junk,127.0.0.1", "other ,127.0.0.1", "other,junk 127.0.0.1", "other,127.0.0.1 junk")
      row("a name", "http://host.example.invalid/", "host.example.invalid", 80, "", "host.example.invalid", "example.invalid", ".example.invalid", "xample.invalid", "other.invalid", "a.invalid, example.invalid", "a.invalid example.invalid", "example.invalid other", "other example.invalid")
      row("an IPv6 address", `http://[::1]:{quietPort}/`, "::1", quietPort, "", "::1", "fd00::/8", "::2")
      origin.close()
      """
    When I run neoc run --allow @lute/net --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      an address	(none)=false 127.0.0.1=true 127.0.0.2=false *=true localhost,*=false 10.0.0.0/8=false 127.0.0.0/8=true 127.0.0.1/32=true 10.0.0.0/abc=false 127.0.0.0/33=false 127.0.0.1 other=true other 127.0.0.1=false 127.0.0.1other=false 127.0.0.2 127.0.0.1=false other junk,127.0.0.1=false other ,127.0.0.1=true other,junk 127.0.0.1=false other,127.0.0.1 junk=true
      a name	(none)=false host.example.invalid=true example.invalid=true .example.invalid=true xample.invalid=false other.invalid=false a.invalid, example.invalid=true a.invalid example.invalid=false example.invalid other=true other example.invalid=false
      an IPv6 address	(none)=false ::1=true fd00::/8=false ::2=false
      """
