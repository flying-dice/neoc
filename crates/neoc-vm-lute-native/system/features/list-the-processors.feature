Feature: List the processors
  As a script author
  I want each processor's model, speed and time breakdown
  So that my script can report on the machine's CPUs

  Reference: Lute v1.0.0 `system.cpus` (`lute/system/src/system.cpp`, libuv's `uv_cpu_info`): a table with one entry per
  processor, each with a `model`, a `speed` and the `times` it has spent in `sys`, `idle`, `irq`, `nice` and `user`.

  Known difference, recorded in story 030: neoc does not have `cpus` yet. Lute reads the times from a Mach call on
  macOS (`host_processor_info`) that no safe Rust API offers, and the workspace forbids unsafe code outside the
  engine's, so the field is absent rather than imitated: a script that calls it fails, where under Lute it lists the
  processors.

  Scenario: cpus is not in the table
    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.cpus)
      """
    When I run neoc run --allow @lute/system main.luau
    Then it exits with status 0
    And stdout is `nil`
