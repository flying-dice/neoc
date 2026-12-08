Feature: Read and change the environment
  As a script author
  I want to read, set, unset and list environment variables
  So that my script can be configured from outside and can configure what it runs

  Reference: Lute v1.0.0 `process.env`, an empty table whose metatable reads (`getenv`), writes (`setenv`, `unsetenv`)
  and walks (`uv_os_environ`) the environment. Each expected output is what Lute v1.0.0 prints for the same script.

  Background: the command lines below are POSIX shell, whatever shell the user has
    Given the environment variable `SHELL` is `/bin/sh`

  Scenario: A script reads the variables it was started with
    Given the environment variable `PROBE_GIVEN` is `given`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.env.PROBE_GIVEN, process.env.PROBE_MISSING)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `given	nil`

  Scenario: A script sets and unsets variables, and lists them as they now are
    Given the environment variable `PROBE_GIVEN` is `given`
    And the environment variable `PROBE_KEPT` is `kept`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      process.env.PROBE_SET = "set here"
      process.env.PROBE_KEPT = "changed"
      process.env.PROBE_GIVEN = nil
      print(process.env.PROBE_SET, process.env.PROBE_GIVEN)
      local seen = {}
      for name, value in process.env do
      	if string.sub(name, 1, 6) == "PROBE_" then
      		table.insert(seen, name .. "=" .. value)
      	end
      end
      table.sort(seen)
      print(table.concat(seen, ","))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      set here	nil
      PROBE_KEPT=changed,PROBE_SET=set here
      """

  # untyped: it sets a variable to a number: Lute's types refuse it, and the runtime takes it as its text
  @untyped
  Scenario: A number set as a variable is kept as its text
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      process.env.PROBE_NUMBER = 42
      print(process.env.PROBE_NUMBER, typeof(process.env.PROBE_NUMBER))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `42	string`

  @unix
  Scenario: The programs a script starts see its changes
    Given the environment variable `PROBE_GIVEN` is `given`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      process.env.PROBE_SET = "set here"
      process.env.PROBE_GIVEN = nil
      print(process.run({ "sh", "-c", 'printf "[%s] [%s]" "$PROBE_SET" "$PROBE_GIVEN"' }).stdout)
      print(process.system('printf "[%s]" "$PROBE_SET"').stdout)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      [set here] []
      [set here]
      """

  Scenario: The other @lute modules see the script's changes
    None of the proxy variables `@lute/net/client` reads for an `http` address is set when the script starts (an empty
    one counts as unset), so what the script sets is the only proxy.

    Given the environment variable `http_proxy` is ``
    And the environment variable `all_proxy` is ``
    And the environment variable `ALL_PROXY` is ``
    And the environment variable `no_proxy` is ``
    And the environment variable `NO_PROXY` is ``
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local client = require("@lute/net/client")
      process.env.all_proxy = "not a proxy"
      local _, through = pcall(client.request :: (string) -> unknown, "http://127.0.0.1:9/")
      process.env.all_proxy = nil
      local _, direct = pcall(client.request :: (string) -> unknown, "http://127.0.0.1:9/")
      print(string.find(tostring(through), "proxy") ~= nil, string.find(tostring(direct), "proxy") == nil)
      """
    When I run neoc run --allow @lute/process,@lute/net/client main.luau
    Then it exits with status 0
    And stdout is `true	true`

  Scenario: A value is read up to its first NUL byte, as Lute's C reads it
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      process.env.PROBE_NUL = "before\0after"
      print(process.env.PROBE_NUL, #process.env.PROBE_NUL)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `before	6`

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: Names the system cannot hold and values that are not strings are refused in Lute's words
    One example of each error Lute raises for `env`; the unit tests hold the variants (an empty name, an unset, a name
    or an index that is not a string).

    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(pcall(function() process.env["A=B"] = "x" end))
      print(pcall(function() process.env.PROBE_TABLE = {} end))
      """
    When I run neoc run --allow @lute/process ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	./main.luau:2: Failed to set environment variable: invalid argument
      false	./main.luau:3: invalid argument #3 to '__newindex' (string expected, got table)
      """
