Feature: Read how long the machine has been up
  As a script author
  I want to know how many seconds the machine has been running
  So that my script can tell a fresh boot from a long-lived machine

  Reference: Lute v1.0.0 `system.uptime`, which is libuv's `uv_uptime`: on macOS the whole seconds from
  `kern.boottime` to now, raised in libuv's words when the system refuses the read; on Linux `/proc/uptime`, with its
  fraction, or the whole seconds of `CLOCK_BOOTTIME` when that file gives nothing. Each expected output is what Lute
  v1.0.0 prints for the same script, checked with `scripts/lute.sh run` on macOS and in Lute's image on Linux.

  Background: the command lines below are POSIX shell, whatever shell the user has
    Given the environment variable `SHELL` is `/bin/sh`

  @macos
  Scenario: On macOS the uptime is the whole seconds since kern.boottime
    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      local process = require("@lute/process")
      local boot = assert(tonumber(string.match(process.system("sysctl -n kern.boottime").stdout, "sec = (%d+)")))
      local seconds = system.uptime()
      print(seconds == math.floor(seconds), math.abs(os.time() - boot - seconds) <= 2)
      """
    When I run neoc run --allow @lute/system,@lute/process main.luau
    Then it exits with status 0
    And stdout is `true	true`

  @linux
  Scenario: On Linux the uptime is /proc/uptime's, with its fraction
    The uptime read between two reads of the file is between them.

    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      local process = require("@lute/process")
      local function proc()
        return assert(tonumber(process.system("cut -d' ' -f1 /proc/uptime").stdout))
      end
      local before = proc()
      local seconds = system.uptime()
      local after = proc()
      print(seconds >= before, seconds <= after)
      """
    When I run neoc run --allow @lute/system,@lute/process main.luau
    Then it exits with status 0
    And stdout is `true	true`

  @macos
  Scenario: A boot time the system refuses is raised in Lute's words
    The script runs the runtime itself under a macOS sandbox profile (`sandbox-exec`) that refuses the read of
    `kern.boottime`, so it holds for Lute as for neoc.

    Given the environment variable `NEOC_ALLOW` is `@lute/system,@lute/process`
    And a file `inner.luau` containing:
      """
      local system = require("@lute/system")
      print(pcall(system.uptime))
      """
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local profile = '(version 1) (allow default) (deny sysctl-read (sysctl-name "kern.boottime"))'
      local result = process.run({ "sandbox-exec", "-p", profile, process.execPath(), "run", "inner.luau" })
      print((string.gsub(result.stdout, "\n$", "")))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is `false	libuv error: operation not permitted`

  @linux @needs-docker
  Scenario: With nothing in /proc/uptime the uptime is whole seconds, as under Lute
    A container with an empty file where `/proc/uptime` is.

    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And the container is created with the options `-v /dev/null:/proc/uptime:ro`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      local seconds = system.uptime()
      print(seconds > 0, seconds == math.floor(seconds))
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is `true	true`
