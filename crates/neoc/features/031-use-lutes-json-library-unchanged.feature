@story-031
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

  @ac-4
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
