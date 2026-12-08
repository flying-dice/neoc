Feature: Choose where a program runs, what it is given and where its output goes
  As a script author
  I want to give a program its working folder, extra environment variables and its standard streams
  So that it runs as the task needs without my script changing its own state

  Reference: Lute v1.0.0 `ProcessRunOptions` and `ProcessSystemOptions` (`cwd`, `env`, `stdio`), read as Lute's
  `parseOptions` reads them. Each expected output is what Lute v1.0.0 prints for the same script.

  Background: the command lines below are POSIX shell, whatever shell the user has
    Given the environment variable `SHELL` is `/bin/sh`

  @unix
  Scenario: The program runs in the folder the options name
    Given a file `reports/summary.txt` containing:
      """
      done
      """
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.run({ "ls" }, { cwd = "reports" }).stdout)
      print(process.run({ "pwd" }, { cwd = "/" }).stdout)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      summary.txt

      /
      """

  @unix
  Scenario: A working folder that does not exist is refused in Lute's words
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(pcall(process.run, { "pwd" }, { cwd = "no-such-folder" } :: process.ProcessRunOptions))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `false	Failed to spawn process: no such file or directory`

  @unix
  Scenario: The options add environment variables for the program alone
    Given the environment variable `PROBE_GIVEN` is `given`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local r = process.run({ "sh", "-c", 'printf "%s+%s" "$PROBE_GIVEN" "$PROBE_EXTRA"' }, { env = { PROBE_EXTRA = "extra" } })
      print(r.stdout, process.env.PROBE_EXTRA)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `given+extra	nil`

  @unix
  Scenario: The program's output goes to neoc's own streams, or nowhere, instead of the result
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local shared = process.run({ "sh", "-c", "echo straight out; echo straight to stderr 1>&2" }, { stdio = "inherit" })
      local quiet = process.system("echo never seen; echo nor this 1>&2", { stdio = "none" })
      local captured = process.system("echo captured", { stdio = "default" })
      print(shared.ok, "[" .. shared.stdout .. "]", quiet.ok, "[" .. quiet.stdout .. quiet.stderr .. "]", captured.stdout)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      straight out
      true	[]	true	[]	captured
      """
    And stderr says `straight to stderr`
    And stderr does not contain `nor this`

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: Options that are not what Lute reads are refused in Lute's words
    One example of each error Lute raises for the options; the unit tests hold the variants (each field, each entry
    point, the index each message names).

    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(pcall(process.run, { "echo" }, "loud"))
      print(pcall(process.run, { "echo" }, { stdio = "loud" }))
      print(pcall(process.run, { "echo" }, { env = "A=1" }))
      print(pcall(process.run, { "echo" }, { cwd = {} }))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	process options must be a table
      false	Invalid stdio kind: loud
      false	process option 'env' must be a table
      false	invalid argument #-1 to 'run' (string expected, got table)
      """
