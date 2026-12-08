Feature: Find the client and the server, and leave the tables as they are
  As a script author
  I want `@lute/net` to hold a client and a server that stay as they are
  So that a script that works with Lute finds the same functions in the same places

  Reference: Lute v1.0.0 `@lute/net` (`lute/net/src/net.cpp` `Net::pushLibrary`: a table of `client` and `server`, made
  read-only; `client.cpp` and `server.cpp` build theirs the same way, and `definitions/net.luau` names the functions).
  Each expected output is what the pinned macOS Lute prints for the same script (`scripts/lute.sh run main.luau`): the
  module has no answer of its own to a platform, so no scenario needs a container.

  Scenario: The tables hold the client's two functions and the server's one
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      local function names(t: { [string]: unknown })
      	local found: { string } = {}
      	for name, value in t do
      		table.insert(found, name .. ":" .. typeof(value))
      	end
      	table.sort(found)
      	return table.concat(found, ",")
      end
      print(names(net :: { [string]: unknown }))
      print(names(net.client :: { [string]: unknown }))
      print(names(net.server :: { [string]: unknown }))
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      client:table,server:table
      request:function,websocket:function
      serve:function
      """

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @untyped
  Scenario: None of the tables can be changed
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      print(table.isfrozen(net), table.isfrozen(net.client), table.isfrozen(net.server))
      print(pcall(function()
      	net.extra = 1
      end))
      print(pcall(function()
      	net.client.request = nil
      end))
      print(pcall(function()
      	net.server.serve = nil
      end))
      print(pcall(setmetatable, net, {}))
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	true	true
      false	./main.luau:4: attempt to modify a readonly table
      false	./main.luau:7: attempt to modify a readonly table
      false	./main.luau:10: attempt to modify a readonly table
      false	attempt to modify a readonly table
      """

  # untyped: it writes to the frozen module tables, to see that refused
  @untyped
  Scenario: The client and the server can be required on their own
    Given a file `main.luau` containing:
      """
      local client = require("@lute/net/client")
      local server = require("@lute/net/server")
      print(typeof(client.request), typeof(client.websocket), typeof(server.serve))
      print(table.isfrozen(client), table.isfrozen(server))
      print(pcall(function()
      	(client :: any).request = nil
      end))
      print(pcall(function()
      	(server :: any).extra = 1
      end))
      """
    When I run neoc run --allow @lute/net/client --allow @lute/net/server main.luau
    Then it exits with status 0
    And stdout is:
      """
      function	function	function
      true	true
      false	./main.luau:6: attempt to modify a readonly table
      false	./main.luau:9: attempt to modify a readonly table
      """
