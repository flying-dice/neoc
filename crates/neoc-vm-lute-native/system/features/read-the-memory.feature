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
      local bytes = assert(tonumber(process.system("sysctl -n hw.memsize").stdout))
      print(system.totalMemory() == bytes / 1048576, system.freeMemory() > 0, system.freeMemory() < system.totalMemory())
      """
    When I run neoc run --allow @lute/system,@lute/process main.luau
    Then it exits with status 0
    And stdout is `true	true	true`

  @macos @neoc-only
  Scenario: A page count the system refuses makes the free memory 0
    neoc reads the free and speculative page counts through `sysctl`, where Lute calls `host_statistics`, so under a
    sandbox profile that refuses the read of `vm.page_free_count` Lute still answers the real count (story 030 records
    the difference) and neoc gives 0, as libuv does when it cannot read the counts.

    Given the environment variable `NEOC_ALLOW` is `@lute/system,@lute/process`
    And a file `inner.luau` containing:
      """
      local system = require("@lute/system")
      print(system.freeMemory(), system.totalMemory() > 0)
      """
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local profile = '(version 1) (allow default) (deny sysctl-read (sysctl-name "vm.page_free_count"))'
      local result = process.run({ "sandbox-exec", "-p", profile, process.execPath(), "run", "inner.luau" })
      print((string.gsub(result.stdout, "\n$", "")))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is `0	true`

  @linux
  Scenario: On Linux the total is MemTotal in MiB and the free memory is part of it
    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      local process = require("@lute/process")
      local kib = assert(tonumber(process.system("awk '/^MemTotal:/ { print $2 }' /proc/meminfo").stdout))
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
