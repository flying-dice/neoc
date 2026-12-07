Feature: Name the operating system, the processor family and the machine
  As a script author
  I want to know which system my script runs on and what the machine is called
  So that it can choose a path, a tool or a message to suit

  Reference: Lute v1.0.0 `system.os`, `system.arch` and `system.hostName` (`lute/system/src/system.cpp`). `os` and `arch`
  are what libuv's `uv_os_uname` gives (`uname -s` and `uname -m`: `Darwin` and `arm64`, `Linux` and `x86_64`), not the
  `linux`, `macos` and `x64` that `definitions/system.luau` documents (logged in
  `.issues/lute/the-system-definitions-do-not-describe-the-values.md`; neoc keeps Lute's values). `hostName` is
  `gethostname`'s. Each expected output is what Lute v1.0.0 prints for the same script, checked with `scripts/lute.sh
  run` on macOS and in Lute's image on Linux.

  Background: the command lines below are POSIX shell, whatever shell the user has
    Given the environment variable `SHELL` is `/bin/sh`

  @unix
  Scenario: os, arch and hostName are what uname and hostname report
    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      local process = require("@lute/process")
      local function line(command)
        return (string.gsub(process.system(command).stdout, "\n$", ""))
      end
      print(system.os == line("uname -s"), system.arch == line("uname -m"), system.hostName() == line("hostname"))
      print(typeof(system.os), typeof(system.arch), typeof(system.hostName()))
      """
    When I run neoc run --allow @lute/system,@lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	true	true
      string	string	string
      """

  @macos
  Scenario: On macOS the system is Darwin
    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.os)
      """
    When I run neoc run --allow @lute/system main.luau
    Then it exits with status 0
    And stdout is `Darwin`

  @linux
  Scenario: On Linux the system is Linux
    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.os)
      """
    When I run neoc run --allow @lute/system main.luau
    Then it exits with status 0
    And stdout is `Linux`

  @macos
  Scenario: A host name the system refuses is raised in Lute's words
    Lute asks `gethostname`, and raises the system's refusal in libuv's words. The script runs the runtime itself under
    a macOS sandbox profile (`sandbox-exec`) that refuses the read of the host name, so it holds for Lute as for neoc.

    Given the environment variable `NEOC_ALLOW` is `@lute/system,@lute/process`
    And a file `inner.luau` containing:
      """
      local system = require("@lute/system")
      print(pcall(system.hostName))
      """
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local profile = '(version 1) (allow default) (deny sysctl-read (sysctl-name "kern.hostname"))'
      local result = process.run({ "sandbox-exec", "-p", profile, process.execPath(), "run", "inner.luau" })
      print((string.gsub(result.stdout, "\n$", "")))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is `false	failed to get hostname: operation not permitted`

  @linux @needs-docker
  Scenario: A host name the system refuses is raised in Lute's words, as under Lute
    A container whose seccomp filter refuses `uname` (what glibc's `gethostname` calls) with `EPERM`: `hostName` is
    refused in libuv's words, and `os` and `arch`, which Lute's `uv_os_uname` then leaves empty, are empty.

    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And the container's system refuses the call `uname`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(pcall(system.hostName))
      print("[" .. system.os .. "]", "[" .. system.arch .. "]")
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is:
      """
      false	failed to get hostname: operation not permitted
      []	[]
      """

  @linux @needs-docker
  Scenario: In Lute's image the system is Linux and the machine the container's
    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.os, system.arch, #system.hostName() > 0)
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout contains `Linux`
