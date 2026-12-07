Feature: Find the program running the script
  As a script author
  I want the path of the program running my script
  So that my script can start another run of it

  Reference: Lute v1.0.0 `process.execPath`, which asks libuv's `uv_exepath`: the path resolved through links, by
  `realpath` on macOS and by the kernel's `/proc/self/exe` on Linux. Each expected output is what Lute v1.0.0 prints
  for the same script on that platform.

  @unix
  Scenario: execPath is the path of the neoc running the script
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.execPath())
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is the resolved path of the neoc under test

  @macos
  Scenario: On macOS a neoc deleted since it started cannot give its path
    Given a copy of neoc at `bin/neoc`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      process.run({ "rm", "bin/neoc" })
      print(pcall(process.execPath))
      """
    When I run bin/neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `false	Failed to get executable path: no such file or directory`

  @linux
  Scenario: On Linux a neoc deleted since it started gives the path the kernel keeps for it
    Given a copy of neoc at `bin/neoc`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      process.run({ "rm", "bin/neoc" })
      print(string.match(process.execPath(), "/bin/neoc %(deleted%)$"))
      """
    When I run bin/neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `/bin/neoc (deleted)`

  @linux @needs-docker
  Scenario: On Linux, where the system will not read the program's link, execPath is refused in libuv's words, as under Lute
    Linux names the running program by the link `/proc/self/exe`. Both run in Lute's image under a seccomp filter that
    refuses to read links.

    Given the environment variable `NEOC_ALLOW` is `@lute/process`
    And the container's system refuses the call `readlinkat`
    And the container's system refuses the call `readlink`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(pcall(process.execPath))
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is `false	Failed to get executable path: operation not permitted`
