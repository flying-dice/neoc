Feature: Grant @lute/net only to the scripts I trust
  As someone running a script
  I want a script to load @lute/net only when I grant it
  So that a script reaches the network and listens for connections only when I allow it

  Reference: neoc's grants (story 003, decision 031). Lute has no permission model; the grant is neoc's, and it trusts
  the script with everything the module can do, which here is sending requests and opening WebSocket connections to
  any host, and listening on any port of this machine. Each of `@lute/net`, `@lute/net/client` and `@lute/net/server`
  is a module of its own, as each is in Lute, so a grant names the ones the script loads.

  Scenario: Without a grant the script cannot load the module
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      print("loaded")
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout does not contain `loaded`
    And stderr says `permission denied for module "@lute/net"`

  Scenario: A grant on the command line lets the script load it
    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      print(typeof(net.client.request), typeof(net.server.serve))
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is `function	function`

  @neoc-only
  Scenario: The grant of the table is not a grant of the client or the server on their own
    Lute has no grants, so this scenario is neoc's own and is not compared with Lute.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      print(typeof(net.client.request))
      local ok, err = pcall(require, "@lute/net/client")
      print(ok, (string.match(tostring(err), 'permission denied for module "[^"]+"')))
      ok, err = pcall(require, "@lute/net/server")
      print(ok, (string.match(tostring(err), 'permission denied for module "[^"]+"')))
      """
    When I run neoc run --no-prompt --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is:
      """
      function
      false	permission denied for module "@lute/net/client"
      false	permission denied for module "@lute/net/server"
      """

  # untyped: it passes a tls table, which Lute's types describe differently, to see it refused
  @neoc-only
  @untyped
  Scenario: A server refuses a TLS configuration that neoc does not build
    Lute's server takes a `tls` table of certificate files (uWebSockets' SSL app). neoc builds no TLS listener, and says
    so (story 030); the client's `https://` works. A server that listens in plain text is the only one this module
    makes.

    Given a file `main.luau` containing:
      """
      local net = require("@lute/net")
      print(pcall(net.server.serve, { handler = function() return "" end, tls = {} }))
      """
    When I run neoc run --allow @lute/net main.luau
    Then it exits with status 0
    And stdout is `false	tls is not supported by neoc's @lute/net/server`
