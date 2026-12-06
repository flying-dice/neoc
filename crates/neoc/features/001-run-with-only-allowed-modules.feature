@story-001
Feature: Run a script with only the modules it was allowed
  As a product engineer
  I want a script to load only the modules I allowed
  So that I can run code I did not write without it quietly reaching the file system, the network or the machine

  Story: [001 Run a script with only the modules it was allowed](../requirements/stories/001-run-with-only-allowed-modules.md)

  @ac-1
  Scenario: A script that uses only Luau runs with no permission and no prompt
    Given a file `main.luau` containing:
      """
      local t = {}
      for i = 1, 3 do t[#t + 1] = i * 2 end
      print(table.concat(t, ","))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is `2,4,6`

  @ac-2
  Scenario: A module that was not allowed cannot touch the file system
    Given a file `main.luau` containing:
      """
      local fs = require("std:fs")
      fs.write("made.txt", "hi")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `permission denied`
    And the file `made.txt` does not exist

  @ac-2
  Scenario: The same module reads and writes once it is allowed
    Given a file `main.luau` containing:
      """
      local fs = require("std:fs")
      fs.write("made.txt", "hi")
      print((fs.read("made.txt")))
      """
    When I run neoc run main.luau --allow std:fs
    Then it exits with status 0
    And stdout is `hi`
    And the file `made.txt` contains `hi`

  @ac-3
  Scenario: The globals that would bypass the module system are absent and the safe ones stay
    Given a file `main.luau` containing:
      """
      local removed = { "load", "loadstring", "dofile", "loadfile", "getfenv", "setfenv", "module",
        "collectgarbage", "gcinfo", "io", "os", "debug", "vector", "integer" }
      local present = {}
      for _, name in ipairs(removed) do
        if _G[name] ~= nil then present[#present + 1] = name end
      end
      if string.dump ~= nil then present[#present + 1] = "string.dump" end
      if coroutine.close ~= nil then present[#present + 1] = "coroutine.close" end
      print("present:" .. table.concat(present, ","))
      local missing = {}
      for _, name in ipairs({ "coroutine", "table", "string", "math", "bit32", "buffer", "require", "package", "print", "pcall", "newproxy", "utf8" }) do
        if _G[name] == nil then missing[#missing + 1] = name end
      end
      print("missing:" .. table.concat(missing, ","))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is:
      """
      present:
      missing:
      """

  @ac-4
  Scenario: Allowing one module does not allow another
    Given a file `main.luau` containing:
      """
      require("lib:http")
      print("http ok")
      require("lib:json")
      print("json ok")
      """
    When I run neoc run main.luau --allow lib:http
    Then it exits with status 1
    And stdout contains `http ok`
    And stdout does not contain `json ok`
    And stderr says `permission denied for module "lib:json"`

  @ac-5
  Scenario: Looking a module up asks nothing, requiring it decides
    Given a file `main.luau` containing:
      """
      print(package.preload["std:fs"] ~= nil)
      print(package.loaded["std:fs"])
      print("before")
      require("std:fs")
      print("after")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stdout is:
      """
      true
      nil
      before
      """
    And stderr says `permission denied`

  @ac-6
  Scenario: An allowed module loads again and again with no further check
    Given a file `main.luau` containing:
      """
      local first = require("std:fs")
      for _ = 1, 50 do assert(require("std:fs") == first) end
      local function again() return require("std:fs") end
      assert(again() == first)
      print("same")
      """
    When I run neoc run main.luau --allow std:fs --no-prompt
    Then it exits with status 0
    And stdout is `same`
