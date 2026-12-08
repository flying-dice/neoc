# untyped: its scripts require `@std/json`, Lute's Luau library, which the type definitions do not cover (story 032)
@story-031
@untyped
Feature: Use Lute's JSON library unchanged
  As a Lute user
  I want require("@std/json") to give me Lute's own JSON library on neoc
  So that my JSON code behaves exactly as it does on Lute

  Story: [031 Use Lute's JSON library unchanged](../requirements/stories/031-use-lutes-json-library-unchanged.md)

  The expected text is what Lute's own serializer writes at the pinned release (v1.0.0), spaces included.

  @ac-1 @ac-2
  Scenario: A document decoded and encoded again comes back as Lute gives it
    Given a file `main.luau` containing:
      """
      local json = require("@std/json")
      print(json.serialize(json.deserialize('[1, "two", true, null, {"k": "v"}, []]')))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is `[1, "two", true, null, { "k": "v" }, []]`

  @ac-1
  Scenario: JSON null decodes to Lute's null sentinel, not nil
    Given a file `main.luau` containing:
      """
      local json = require("@std/json")
      local value = json.deserialize('{"a": null}')
      print(value.a == json.null, value.a ~= nil)
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is `true	true`

  @ac-1
  Scenario: An empty object made with json.object stays an object
    Given a file `main.luau` containing:
      """
      local json = require("@std/json")
      print(json.serialize({ empty = json.object({}) }))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is `{ "empty": { }}`

  @ac-3
  Scenario: A file requires its neighbours by path, relative to itself
    Given a file `app/main.luau` containing:
      """
      print(require("./lib/greet")("ada"))
      """
    And a file `app/lib/greet.luau` containing:
      """
      local punctuation = require("../shared/punctuation")
      return function(name) return "hello " .. name .. punctuation end
      """
    And a file `app/shared/punctuation.luau` containing:
      """
      return "!"
      """
    When I run neoc run app/main.luau
    Then it exits with status 0
    And stdout is `hello ada!`

  # AC 3, the edges of require by path: what Lute v1.0.0 prints for the same script, run as `./main.luau`, recorded
  # when the scenario was written. A file that cannot be read is left out: Lute v1.0.0 reads it as empty (a Lute bug,
  # .issues/lute/an-unreadable-module-is-read-as-empty.md), and neoc names it with the reason (feature 030).

  @ac-3
  Scenario: A snippet run with -e requires paths from the folder it runs in
    Given a file `lib/greet.luau` containing:
      """
      return "hello from lib"
      """
    When I run neoc run -e 'print(require("./lib/greet"))'
    Then it exits with status 0
    And stdout is `hello from lib`

  @ac-3
  Scenario: An alias in .luaurc names a folder that require paths start from
    Given a file `.luaurc` containing:
      """
      { "aliases": { "lib": "./libs" } }
      """
    And a file `libs/greet.luau` containing:
      """
      return "hello from an alias"
      """
    And a file `main.luau` containing:
      """
      print(require("@lib/greet"))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is `hello from an alias`

  @ac-3
  Scenario: An alias in .config.luau names a folder for the files under it
    Given a file `tools/.config.luau` containing:
      """
      return { luau = { aliases = { shared = "./common" } } }
      """
    And a file `tools/common/thing.luau` containing:
      """
      return "found through .config.luau"
      """
    And a file `tools/use.luau` containing:
      """
      return require("@shared/thing")
      """
    And a file `main.luau` containing:
      """
      print(require("./tools/use"))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is `found through .config.luau`

  @ac-3
  Scenario: A folder's init file is the folder's module, and @self is that folder
    Given a file `pkg/init.luau` containing:
      """
      return "pkg, with " .. require("@self/inner")
      """
    And a file `pkg/inner.luau` containing:
      """
      return "its inner file"
      """
    And a file `main.luau` containing:
      """
      print(require("./pkg"))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is `pkg, with its inner file`

  @ac-3
  Scenario: A require path that cannot be resolved says why, as Lute says it
    Given a file `twice/mod.luau` containing:
      """
      return "luau"
      """
    And a file `twice/mod.lua` containing:
      """
      return "lua"
      """
    And a file `both/init.luau` containing:
      """
      return 1
      """
    And a file `both/init.lua` containing:
      """
      return 2
      """
    And a file `main.luau` containing:
      """
      print(pcall(require, "./twice/mod"))
      print(pcall(require, "./both"))
      print(pcall(require, "./nope"))
      print(pcall(require, "@nowhere/x"))
      print(pcall(require, "../outside"))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	error requiring module "./twice/mod": could not resolve child component "mod" (ambiguous)
      false	error requiring module "./both": could not resolve child component "both" (ambiguous)
      false	error requiring module "./nope": could not resolve child component "nope"
      false	error requiring module "@nowhere/x": @nowhere is not a valid alias
      false	error requiring module "../outside": could not get parent of requiring context
      """
