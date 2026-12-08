@story-017
Feature: Understand a failure from its message
  As a product engineer or someone reading a CI log
  I want a failure to say what happened and where
  So that I never have to read neoc's source to fix a run

  Story: [017 Understand a failure from its message](../requirements/stories/017-understand-a-failure.md)

  # untyped: it deliberately indexes nil: what is tested is the report
  @ac-8
  @untyped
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

  # untyped: it deliberately indexes nil: what is tested is the report
  @ac-8
  @untyped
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

  # untyped: it indexes nil on purpose, to see how the failure is reported
  @ac-8
  @untyped
  Scenario: An error in an inline snippet names <eval> and its line
    When I run neoc run -e 'local t = nil; print(t.field)'
    Then it exits with status 1
    And stderr says `<eval>:1: attempt to index nil with 'field'`

  # decision 034: a module's table error passes through require unchanged, and the failure still names the module
  @ac-8
  Scenario: A table a required module raises and nothing catches still names that module's file and line
    Given a file `config.luau` containing:
      """
      local settings = {}
      -- a typed error, raised at the top level
      error({ kind = "not_found" })
      """
    And a file `main.luau` containing:
      """
      local config = require("./config")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `./config.luau:3`
    And stderr says `./main.luau:1`
    And stderr says `stacktrace:`

  # Lute prints `unknown error while running module` for the message (it ignores `__tostring`), then the same frames
  @ac-8
  Scenario: A table with a __tostring that a required module raises and nothing catches still names that module's file and line
    Given a file `config.luau` containing:
      """
      local settings = {}
      -- a typed error with a message of its own
      error(setmetatable({ kind = "not_found" }, { __tostring = function() return "config not found" end }))
      """
    And a file `main.luau` containing:
      """
      local config = require("./config")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `config not found [C] function error ./config.luau:3 stacktrace: [C] function require ./main.luau:1`

  # a module found by name adds no frames of its own, as for a string error, and keeps those of the module it passes on
  @ac-8
  Scenario: A table a module required by path raises through a module found by name still names the module that raised it
    Given a file `config.luau` containing:
      """
      local settings = {}
      -- a typed error, raised at the top level
      error({ kind = "not_found" })
      """
    And a file `outer.luau` containing:
      """
      return require("./config")
      """
    And a file `main.luau` containing:
      """
      local outer = require("outer")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `[C] function error ./config.luau:3 stacktrace: [C] function require ./main.luau:1`

  # a script that caught the failure and raised its own error of the same text gets no module frames
  @ac-8
  Scenario: An error a script raises after it caught a module's failure names no module
    Given a file `config.luau` containing:
      """
      error(setmetatable({ kind = "not_found" }, { __tostring = function() return "config not found" end }))
      """
    And a file `main.luau` containing:
      """
      local ok = pcall(require, "./config")
      error("config not found", 0)
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `config not found stacktrace: [C] function error ./main.luau:2`
    And stderr does not contain `./config.luau`

  # the frames are those of the load the main thread waited for, not of a later load that raised the same table
  @ac-8
  Scenario: A thread that waited for a module another thread loaded names that module when the table it raised goes uncaught
    Given a file `failure.luau` containing:
      """
      return { kind = "not_found" }
      """
    And a file `a.luau` containing:
      """
      local task = require("@lute/task")
      local failure = require("./failure")
      task.wait(0.05)
      error(failure)
      """
    And a file `b.luau` containing:
      """
      local failure = require("./failure")
      error(failure)
      """
    And a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.spawn(function()
        -- this task loads ./a, catches its failure and loads ./b before the main thread runs again
        pcall(require, "./a")
        pcall(require, "./b")
      end)
      require("./a")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 1
    And stderr says `[C] function error ./a.luau:4 stacktrace: [C] function require ./main.luau:7`
    And stderr does not contain `./b.luau`

  # untyped: it deliberately requires a misspelt module: what is tested is the report
  @ac-2 @ac-10
  @untyped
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

  # untyped: it deliberately requires a module that is not there: what is tested is the report
  @ac-2 @ac-10
  @untyped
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

  # untyped: it deliberately requires a module that is not there: what is tested is the report
  @ac-2 @ac-10
  @untyped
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

  # untyped: it deliberately requires modules that are not there, through preload entries that are not loaders: what is tested is the report
  @ac-2 @ac-10
  @untyped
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

  # untyped: its module comes from a package loader the script installs, which no static check can resolve
  @ac-2 @ac-8
  @untyped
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
