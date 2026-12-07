Feature: Find the folder for temporary files
  As a script author
  I want the folder the system keeps for temporary files
  So that my script writes its scratch files where the system expects them

  Reference: Lute v1.0.0 `system.tmpdir`, which is libuv's `uv_os_tmpdir`: the first of `TMPDIR`, `TMP`, `TEMP` and
  `TEMPDIR` that is set, even to nothing, else `/tmp`, with one trailing `/` dropped unless that is all there is. Each
  expected output is what Lute v1.0.0 prints for the same script, checked with `scripts/lute.sh run` on macOS and in
  Lute's image on Linux.

  @unix
  Scenario: A trailing slash is dropped
    Given the environment variable `TMPDIR` is `/var/scratch/`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.tmpdir())
      """
    When I run neoc run --allow @lute/system main.luau
    Then it exits with status 0
    And stdout is `/var/scratch`

  @unix
  Scenario: The root folder keeps its slash
    Given the environment variable `TMPDIR` is `/`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.tmpdir())
      """
    When I run neoc run --allow @lute/system main.luau
    Then it exits with status 0
    And stdout is `/`

  @unix
  Scenario: TMPDIR comes before the others, even when it is empty
    Given the environment variable `TMPDIR` is `/first/`
    And the environment variable `TMP` is `/second`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.tmpdir())
      """
    When I run neoc run --allow @lute/system main.luau
    Then it exits with status 0
    And stdout is `/first`

  @unix
  Scenario: A variable set to nothing is the answer, as it is under Lute
    Given the environment variable `TMPDIR` is ``
    And the environment variable `TMP` is `/second`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print("[" .. system.tmpdir() .. "]")
      """
    When I run neoc run --allow @lute/system main.luau
    Then it exits with status 0
    And stdout is `[]`

  @unix
  Scenario: Without TMPDIR the next variable set is the folder, and with none set it is /tmp
    The script runs the runtime itself under `env`, which removes and sets the variables, so it holds for Lute as for
    neoc.

    Given the environment variable `NEOC_ALLOW` is `@lute/system,@lute/process`
    And a file `inner.luau` containing:
      """
      local system = require("@lute/system")
      print(system.tmpdir())
      """
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local function tmpdir(...)
        local command = { "env", ... }
        table.insert(command, process.execPath())
        table.insert(command, "run")
        table.insert(command, "inner.luau")
        return (string.gsub(process.run(command).stdout, "\n$", ""))
      end
      print(tmpdir("-u", "TMPDIR", "TMP=/second/", "TEMP=/third"))
      print(tmpdir("-u", "TMPDIR", "-u", "TMP", "TEMP=/third/", "TEMPDIR=/fourth"))
      print(tmpdir("-u", "TMPDIR", "-u", "TMP", "-u", "TEMP", "TEMPDIR=/fourth/"))
      print(tmpdir("-u", "TMPDIR", "-u", "TMP", "-u", "TEMP", "-u", "TEMPDIR"))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is:
      """
      /second
      /third
      /fourth
      /tmp
      """

  @linux @needs-docker
  Scenario: Without TMPDIR the next variable set is the folder, as under Lute
    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And the environment variable `TMP` is `/second/`
    And the environment variable `TEMP` is `/third`
    And the container's programs start without `TMPDIR`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.tmpdir())
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is `/second`

  @linux @needs-docker
  Scenario: With none of the variables set the folder is /tmp, as under Lute
    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And the container's programs start without `TMPDIR`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(system.tmpdir())
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is `/tmp`
