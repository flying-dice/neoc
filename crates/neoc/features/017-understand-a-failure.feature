@story-017
Feature: Understand a failure from its message
  As a product engineer or someone reading a CI log
  I want a failure to say what happened and where
  So that I never have to read neoc's source to fix a run

  Story: [017 Understand a failure from its message](../requirements/stories/017-understand-a-failure.md)

  @ac-8
  Scenario: A runtime error in the script names its file and line as Lute does
    Given a file `main.luau` containing:
      """
      local t = nil
      print(t.field)
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `main.luau:2: attempt to index nil with 'field'`
    And stderr does not contain `[string`

  @ac-8
  Scenario Outline: A runtime error in a file the script requires names that file and line
    Given a file `lib/broken.luau` containing:
      """
      local t = nil
      return t.field
      """
    And a file `main.luau` containing:
      """
      require(<name>)
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `lib/broken.luau:2: attempt to index nil with 'field'`
    And stderr does not contain `[string`

    Examples:
      | name             |
      | "./lib/broken"   |
      | "lib.broken"     |

  @ac-8
  Scenario: An error in an inline snippet names <eval> and its line
    When I run neoc run -e 'local t = nil; print(t.field)'
    Then it exits with status 1
    And stderr says `<eval>:1: attempt to index nil with 'field'`

  @ac-2 @ac-10
  Scenario: A misspelt built-in is a module not found at its require, with the closest name
    Given a file `main.luau` containing:
      """
      local x = 1
      local json = require("@neoc/jsn")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `neoc::E0001`
    And stderr says `module '@neoc/jsn' not found`
    And stderr says `main.luau:2`
    And stderr says `did you mean "@neoc/json"?`
    And stderr does not contain `stacktrace:`

  @ac-2 @ac-10
  Scenario: A module no loader found is a module not found, whatever a loader of the script's own says
    Given a file `main.luau` containing:
      """
      table.insert(package.loaders, 1, function(name) return "no matching plugin" end)
      local plugin = require("plugin_thing")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `neoc::E0001`
    And stderr says `module 'plugin_thing' not found`
    And stderr says `main.luau:2`
    And stderr says `no matching plugin`
    And stderr says `no file './plugin_thing.luau'`
    And stderr does not contain `stacktrace:`

  @ac-2 @ac-10
  Scenario: A loader's own "no field" answer is one of the places tried, in the order the loaders said them
    Given a file `main.luau` containing:
      """
      table.insert(package.loaders, 1, function(name) return "no field 'plugin_thing' in the workspace registry" end)
      local plugin = require("plugin_thing")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `neoc::E0001`
    And stderr contains these in order:
      """
      tried:
      no field 'plugin_thing' in the workspace registry
      no file './plugin_thing.luau'
      """

  @ac-2 @ac-10
  Scenario: A preload entry that says why a module is not there is a place tried, and only a function is available
    Given a file `main.luau` containing:
      """
      package.preload["acme:table"] = setmetatable({}, { __call = function() return {} end })
      package.preload["acme:jsn"] = "offline until the registry is back"
      package.preload["acme:json"] = function() return {} end
      local ready = true
      local json = require("acme:jsn")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `neoc::E0001`
    And stderr says `module 'acme:jsn' not found`
    And stderr says `available: acme:json`
    And stderr does not contain `acme:table`
    And stderr contains these in order:
      """
      tried:
      offline until the registry is back
      """

  @ac-2 @ac-8
  Scenario: A loader that raises is that loader's failure, reported as Lute reports an error
    Given a file `main.luau` containing:
      """
      table.insert(package.loaders, 1, function(name) error("module '" .. name .. "' not found: registry unavailable", 0) end)
      local plugin = require("plugin_thing")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `module 'plugin_thing' not found: registry unavailable`
    And stderr says `stacktrace:`
    And stderr does not contain `neoc::E0001`

  @ac-2 @ac-8
  Scenario Outline: A script's own error that quotes a failed require keeps its message and Lute's report
    Given a file `main.luau` containing:
      """
      local ok, err = pcall(require, <name>)
      error("Cannot load the configured JSON backend: " .. tostring(err))
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `./main.luau:2: Cannot load the configured JSON backend: `
    And stderr says `stacktrace:`
    And stderr says `[C] function error`
    And stderr does not contain `neoc::E0001`

    Examples:
      | name           |
      | "nothing_here" |
      | "@neoc/jsn"    |
