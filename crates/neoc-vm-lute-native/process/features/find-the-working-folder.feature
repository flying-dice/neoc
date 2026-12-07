Feature: Find the folder the script runs in
  As a script author
  I want to know the working folder my script was started in
  So that I can find files given relative to it

  Reference: Lute v1.0.0 `process.cwd`, which asks libuv's `uv_cwd` (`getcwd`). Each expected output is what Lute
  v1.0.0 prints for the same script.

  Background: the command lines below are POSIX shell, whatever shell the user has
    Given the environment variable `SHELL` is `/bin/sh`

  @unix
  Scenario: cwd is the folder neoc was started in, as the system names it
    Given a file `project/main.luau` containing:
      """
      local process = require("@lute/process")
      local system = process.run({ "pwd", "-P" }).stdout
      print(process.cwd() == string.gsub(system, "\n$", ""), string.match(process.cwd(), "[^/]+$"))
      """
    And I am in the folder `project`
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `true	project`

  @unix
  Scenario: A working folder that was removed is refused in Lute's words
    Given a file `gone/placeholder.txt` containing:
      """
      removed by the script
      """
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.system('rm -r "$PWD"').ok)
      print(pcall(process.cwd))
      """
    And I am in the folder `gone`
    When I run neoc run --allow @lute/process ../main.luau
    Then it exits with status 0
    And stdout is:
      """
      true
      false	failed to get current working directory: no such file or directory
      """
