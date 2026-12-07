Feature: Find the user's home folder
  As a script author
  I want to find the home folder of the user running my script
  So that I can read and write the user's own files

  Reference: Lute v1.0.0 `process.homedir`, which asks libuv's `uv_os_homedir`: `HOME` when it is set, else the
  account's entry in the system's password database. Each expected output is what Lute v1.0.0 prints for the same
  script.

  Background: the command lines below are POSIX shell, whatever shell the user has
    Given the environment variable `SHELL` is `/bin/sh`

  @unix
  Scenario: homedir is the HOME neoc was started with
    Given the environment variable `HOME` is `/home/someone`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.homedir())
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `/home/someone`

  @unix
  Scenario: A HOME the script sets is the one homedir gives
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      process.env.HOME = "/elsewhere"
      print(process.homedir())
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `/elsewhere`

  @unix
  Scenario: With HOME unset, homedir is the account's home from the system
    Given the environment variable `HOME` is `/not/the/account/home`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      process.env.HOME = nil
      local account = process.system("eval echo ~$(id -un)").stdout
      print(process.homedir() == string.gsub(account, "\n$", ""), process.homedir() ~= "/not/the/account/home")
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `true	true`
