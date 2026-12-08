@story-003
Feature: Grant modules with flags and the environment
  As a product engineer or a CI author
  I want to allow modules on the command line or in the environment
  So that a run never needs a prompt and the permissions are visible where the run is configured

  Story: [003 Grant modules with flags](../requirements/stories/003-grant-modules-with-flags.md)

  @ac-10
  Scenario: NEOC_ALLOW allows the modules it names, written as --allow takes them
    Given a file `main.luau` containing:
      """
      local fs = require("@neoc/fs")
      local json = require("@neoc/json")
      fs.write("made.txt", "hi")
      print((fs.read("made.txt")))
      """
    And the environment variable `NEOC_ALLOW` is `@neoc/fs,@neoc/json`
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `hi`

  @ac-10
  Scenario: NEOC_ALLOW and --allow are combined, neither replaces the other
    Given a file `main.luau` containing:
      """
      require("@neoc/fs")
      require("@neoc/json")
      print("both")
      """
    And the environment variable `NEOC_ALLOW` is `@neoc/json`
    When I run neoc run --allow @neoc/fs --no-prompt main.luau
    Then it exits with status 0
    And stdout is `both`

  @ac-10
  Scenario: NEOC_ALLOW allows one module and not another
    Given a file `main.luau` containing:
      """
      require("@neoc/json")
      print("json ok")
      require("@neoc/fs")
      print("fs ok")
      """
    And the environment variable `NEOC_ALLOW` is `@neoc/json`
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout contains `json ok`
    And stdout does not contain `fs ok`
    And stderr says `permission denied for module "@neoc/fs"`

  @ac-10
  Scenario: An inline snippet and a package are allowed what NEOC_ALLOW names
    Given a zip archive `app.zip` holding the file `main.luau` containing:
      """
      require("@neoc/base64")
      print("package ok")
      """
    And the environment variable `NEOC_ALLOW` is `@neoc/base64`
    When I run neoc run --no-prompt app.zip
    Then it exits with status 0
    And stdout is `package ok`
    When I run neoc run --no-prompt -e 'print(require("@neoc/base64").encode("hello"))'
    Then it exits with status 0
    And stdout is `aGVsbG8=`

  # untyped: it requires `@std/*`, Lute's Luau library, which the type definitions do not cover (story 032)
  @ac-5
  @untyped
  Scenario: A module refused inside Lute's library keeps its diagnostic, uncaught and under pcall
    Given a file `main.luau` containing:
      """
      local ok, err = pcall(require, "@std/path")
      print(tostring(ok) .. ": " .. tostring(tostring(err):match('permission denied for module "[^"]+"')))
      require("@std/path")
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout is `false: permission denied for module "@lute/system"`
    And stderr says `neoc::E0004`
    And stderr says `permission denied for module "@lute/system"`
    And stderr says `--allow @lute/system`
    And stderr does not contain `unknown error while running module`

  @ac-11
  Scenario: A neoc that a script starts is allowed what NEOC_ALLOW allows
    Given a file `parent.luau` containing:
      """
      local process = require("@lute/process")
      local result = process.run({ process.execPath(), "child.luau" })
      print("child: " .. result.stdout:gsub("\n", ""))
      print("refused: " .. tostring(result.stderr:match('permission denied for module "[^"]+"')))
      """
    And a file `child.luau` containing:
      """
      require("@lute/system")
      print("allowed")
      """
    And the environment variable `NEOC_ALLOW` is `@lute/process,@lute/system`
    When I run neoc run --no-prompt parent.luau
    Then it exits with status 0
    And stdout is:
      """
      child: allowed
      refused: nil
      """

  @ac-11
  Scenario: A flag is not handed down to a neoc the script starts
    Given a file `parent.luau` containing:
      """
      local process = require("@lute/process")
      local result = process.run({ process.execPath(), "child.luau" })
      print("refused: " .. tostring(result.stderr:match('permission denied for module "[^"]+"')))
      """
    And a file `child.luau` containing:
      """
      require("@lute/system")
      print("allowed")
      """
    When I run neoc run --allow @lute/process,@lute/system --no-prompt parent.luau
    Then it exits with status 0
    And stdout is `refused: permission denied for module "@lute/system"`

  @ac-12
  Scenario: A module in NEOC_ALLOW that does not exist stops the run before it starts
    Given a file `main.luau` containing:
      """
      print("started")
      """
    And the environment variable `NEOC_ALLOW` is `@neoc/jsn`
    When I run neoc run main.luau
    Then it exits with status 1
    And stdout does not contain `started`
    And stderr says `unknown module "@neoc/jsn" in NEOC_ALLOW`
    And stderr says `did you mean "@neoc/json"?`

  @ac-12
  Scenario: An empty NEOC_ALLOW allows nothing
    Given a file `main.luau` containing:
      """
      print((pcall(require, "@neoc/fs")))
      """
    And the environment variable `NEOC_ALLOW` is ``
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `false`

  # a compiled executable is `app` on Unix and `app.exe` on Windows
  @ac-13 @unix
  Scenario: A compiled executable loads only what it was built with, whatever NEOC_ALLOW says
    Given a file `app/main.luau` containing:
      """
      require("@neoc/fs")
      print("loaded")
      """
    And I have run neoc compile app
    And the environment variable `NEOC_ALLOW` is `@neoc/fs`
    When I run ./app/app
    Then it exits with status 1
    And stdout does not contain `loaded`
    And stderr says `this executable was built without it`
