Feature: Count the threads my script can use
  As a script author
  I want to know how many threads my program may run on at once
  So that I size a pool of workers to the machine, or to the limit a container gives it

  Reference: Lute v1.0.0 `system.threadCount`, which is libuv's `uv_available_parallelism`: the processors the
  program may run on, and on Linux lowered to what its cgroup's CPU quota, scaled by its CPU weight, allows; always a
  whole number of at least 1. Each expected output is what Lute v1.0.0 prints for the same script, checked with
  `scripts/lute.sh run` on macOS and in Lute's image on Linux, where the container's limits are set up from outside.

  @macos
  Scenario: On macOS threadCount is the number of logical processors
    Given the environment variable `SHELL` is `/bin/sh`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      local process = require("@lute/process")
      local processors = tonumber(process.system("sysctl -n hw.ncpu").stdout)
      print(system.threadCount() == processors, system.threadCount() == math.floor(system.threadCount()))
      """
    When I run neoc run --allow @lute/system,@lute/process main.luau
    Then it exits with status 0
    And stdout is `true	true`

  @linux @needs-docker
  Scenario: A container's threadCount is the same under neoc as under Lute
    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.threadCount() >= 1, system.threadCount() == math.floor(system.threadCount()))
      print(system.threadCount())
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout contains `true	true`

  @linux @needs-docker
  Scenario: A CPU quota lowers threadCount, as it does under Lute
    A container limited to one and a half processors: libuv truncates the quota to 1.

    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And the container is created with the options `--cpus=1.5`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.threadCount())
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is `1`

  @linux @needs-docker
  Scenario: A quota below the processors is the count, and a lower CPU weight scales it, as under Lute
    A container limited to two processors, then to two at a fifth of the default weight (libuv multiplies the quota
    by the weight, which brings 2 to 0.4, and the count is at least 1).

    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And the container is created with the options `--cpus=2 --cpu-shares=512`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.threadCount())
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is `1`

  @linux @needs-docker
  Scenario: The processors a container is pinned to are the count, as under Lute
    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And the container is created with the options `--cpuset-cpus=0`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.threadCount())
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is `1`

  @linux @needs-docker
  Scenario: A system that refuses to say which processors the program may use still gives a count, as under Lute
    A seccomp filter that refuses `sched_getaffinity`: libuv falls back to the processors it counts without it.

    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And the container's system refuses the call `sched_getaffinity`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.threadCount() >= 1)
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is `true`
