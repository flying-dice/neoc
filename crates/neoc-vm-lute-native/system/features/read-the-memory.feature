Feature: Read the machine's total and free memory
  As a script author
  I want to know how much memory the machine has and how much of it is free
  So that my script can size its work to fit

  Reference: Lute v1.0.0 `system.totalMemory` and `system.freeMemory`, which are libuv's `uv_get_total_memory` and
  `uv_get_free_memory` divided by 1048576: a number of MiB, not the bytes `definitions/system.luau` documents (logged
  in `.issues/lute/the-system-definitions-do-not-describe-the-values.md`; neoc keeps Lute's values). Each expected
  output is what Lute v1.0.0 prints for the same script, checked with `scripts/lute.sh run` on macOS and in Lute's
  image on Linux.

  Background: the command lines below are POSIX shell, whatever shell the user has
    Given the environment variable `SHELL` is `/bin/sh`

  @macos
  Scenario: On macOS the total is hw.memsize in MiB and the free memory is part of it
    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      local process = require("@lute/process")
      local bytes = tonumber(process.system("sysctl -n hw.memsize").stdout)
      print(system.totalMemory() == bytes / 1048576, system.freeMemory() > 0, system.freeMemory() < system.totalMemory())
      """
    When I run neoc run --allow @lute/system,@lute/process main.luau
    Then it exits with status 0
    And stdout is `true	true	true`

  @linux
  Scenario: On Linux the total is MemTotal in MiB and the free memory is part of it
    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      local process = require("@lute/process")
      local kib = tonumber(process.system("awk '/^MemTotal:/ { print $2 }' /proc/meminfo").stdout)
      print(system.totalMemory() == kib / 1024, system.freeMemory() > 0, system.freeMemory() < system.totalMemory())
      """
    When I run neoc run --allow @lute/system,@lute/process main.luau
    Then it exits with status 0
    And stdout is `true	true	true`

  @linux @needs-docker
  Scenario: The memory of a container is the same under neoc as under Lute
    Both read the machine's memory, which a container does not limit for them: the total is the same to the byte.

    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.totalMemory(), system.freeMemory() > 0, system.freeMemory() < system.totalMemory())
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout contains `true	true`
