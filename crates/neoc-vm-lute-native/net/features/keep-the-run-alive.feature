Feature: A server keeps the run alive until it is closed
  As a script author
  I want a script that starts a server to go on serving after its last line
  So that a script can be a server

  Reference: Lute v1.0.0 `lute/net/src/server.cpp`: a listening server is a libuv handle, which keeps Lute's loop (and so
  the run) alive until `close()`. The script below ends at once, a second `neoc` asks the server for a page twice, and
  the shell script checks that the first is still running before it stops it (checked with the pinned macOS Lute: the
  same script prints the same, with `lute run`). The two processes meet at files: the server creates `ready` once it
  listens, and the client waits for it.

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

  @unix
  Scenario: A script that ends after serve is still serving
    Given the environment variable `SHELL` is `/bin/sh`
    And a copy of neoc at `bin/neoc`
    And a file `server.luau` containing:
      """
      local net = require("@lute/net")
      local fs = require("@lute/fs")
      local server = net.server.serve({
      	port = 0,
      	handler = function()
      		return "hello"
      	end,
      })
      local portFile = fs.open("port.txt", "w")
      fs.write(portFile, tostring(server.port))
      fs.close(portFile)
      fs.close(fs.open("ready", "w"))
      """
    And a file `client.luau` containing:
      """
      local net = require("@lute/net")
      local fs = require("@lute/fs")
      local task = require("@lute/task")
      for _ = 1, 400 do
      	if fs.exists("ready") then
      		break
      	end
      	task.wait(0.05)
      end
      assert(fs.exists("ready"), "the server never came up")
      local portFile = fs.open("port.txt", "r")
      local port = fs.read(portFile)
      fs.close(portFile)
      print(net.client.request(`127.0.0.1:{port}/hello`).body)
      print(net.client.request(`127.0.0.1:{port}/hello`).body)
      """
    And a file `run.sh` containing:
      """
      ./bin/neoc run --allow @lute/net --allow @lute/fs server.luau &
      server=$!
      ./bin/neoc run --allow @lute/net --allow @lute/fs --allow @lute/task client.luau
      if kill -0 $server 2> /dev/null; then echo "the server is still running"; else echo "the server has ended"; fi
      kill $server
      wait $server
      """
    When I run /bin/sh run.sh
    Then it exits with status 143
    And stdout is:
      """
      hello
      hello
      the server is still running
      """
