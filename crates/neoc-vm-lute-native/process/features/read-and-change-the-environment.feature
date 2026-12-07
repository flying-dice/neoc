Feature: Read and change the environment
  As a script author
  I want to read, set, unset and list environment variables
  So that my script can be configured from outside and can configure what it runs

  Reference: Lute v1.0.0 `process.env`, an empty table whose metatable reads (`getenv`), writes (`setenv`, `unsetenv`)
  and walks (`uv_os_environ`) the environment. Each expected output is what Lute v1.0.0 prints for the same script.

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
      process.env.PROBE_NUMBER = 42
      process.env.PROBE_KEPT = "changed"
      process.env.PROBE_GIVEN = nil
      print(process.env.PROBE_SET, process.env.PROBE_NUMBER, typeof(process.env.PROBE_NUMBER), process.env.PROBE_GIVEN)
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
      set here	42	string	nil
      PROBE_KEPT=changed,PROBE_NUMBER=42,PROBE_SET=set here
      """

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
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local client = require("@lute/net/client")
      process.env.all_proxy = "not a proxy"
      local _, through = pcall(client.request, "http://127.0.0.1:9/")
      process.env.all_proxy = nil
      local _, direct = pcall(client.request, "http://127.0.0.1:9/")
      print(string.find(through, "proxy") ~= nil, string.find(direct, "proxy") == nil)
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

  Scenario: Names the system cannot hold and values that are not strings are refused in Lute's words
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.env[""], process.env["A=B"])
      print(pcall(function() process.env["A=B"] = "x" end))
      print(pcall(function() process.env.PROBE_TABLE = {} end))
      print(pcall(function() return process.env[true] end))
      """
    When I run neoc run --allow @lute/process ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      nil	nil
      false	./main.luau:3: Failed to set environment variable: invalid argument
      false	./main.luau:4: invalid argument #3 to '__newindex' (string expected, got table)
      false	./main.luau:5: invalid argument #2 to '__index' (string expected, got boolean)
      """
