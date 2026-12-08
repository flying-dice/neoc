Feature: Run a command line through the shell
  As a script author
  I want to run a command line through a shell
  So that I can use pipes, redirection and the rest of the shell's syntax

  Reference: Lute v1.0.0 `process.system`: the shell is the options' `system`, else `$SHELL`, else `/bin/sh`, run with
  `-c` and the command line. Each expected output is what Lute v1.0.0 prints for the same script.

  @unix
  Scenario: system runs the command line in the user's shell
    Given the environment variable `SHELL` is `/bin/sh`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local r = process.system('printf "%s ran: " "$0"; echo hello | tr a-z A-Z')
      print(r.ok, r.exitcode, r.stdout)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `true	0	/bin/sh ran: HELLO`

  @unix
  Scenario: The options name the shell, in place of the user's
    Given the environment variable `SHELL` is `false`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.system("echo hi").ok)
      print(process.system('printf "%s" "$0"', { system = "sh" }).stdout)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      false
      sh
      """

  @unix
  Scenario: With no shell named anywhere the command line runs in /bin/sh
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      process.env.SHELL = nil
      print(process.system('printf "%s" "$0"').stdout)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `/bin/sh`

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: system refuses what is not a non-empty command line, in Lute's words
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(pcall(process.system))
      print(pcall(process.system, ""))
      print(pcall(process.system, {}))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	missing argument #1 to 'system' (string expected)
      false	process.system requires a non-empty string as the command
      false	invalid argument #1 to 'system' (string expected, got table)
      """
