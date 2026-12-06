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
    # As a user I expect it to finish within 2,442 ms: ceil(5 x 488.3 ms), the accepted median of test_a_script_with_no_require_runs_with_no_permission_and_no_prompt
    And it finishes within 2442 ms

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
    # As a user I expect it to finish within 1,839 ms: ceil(5 x 367.8 ms), the accepted median of test_unallowed_std_fs_cannot_read_or_write_a_file_until_allowed
    And it finishes within 1839 ms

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
    # As a user I expect it to finish within 1,839 ms: ceil(5 x 367.8 ms), the accepted median of test_unallowed_std_fs_cannot_read_or_write_a_file_until_allowed
    And it finishes within 1839 ms

  @ac-3
  Scenario: The globals that would bypass the module system are absent and the safe ones stay
    Given a file `main.luau` containing:
      """
      local removed = { "load", "loadstring", "dofile", "loadfile", "getfenv", "setfenv", "newproxy", "module",
        "collectgarbage", "gcinfo", "io", "os", "debug", "utf8", "vector", "integer" }
      local present = {}
      for _, name in ipairs(removed) do
        if _G[name] ~= nil then present[#present + 1] = name end
      end
      if string.dump ~= nil then present[#present + 1] = "string.dump" end
      if coroutine.close ~= nil then present[#present + 1] = "coroutine.close" end
      print("present:" .. table.concat(present, ","))
      local missing = {}
      for _, name in ipairs({ "coroutine", "table", "string", "math", "bit32", "buffer", "require", "package", "print", "pcall" }) do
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
    # As a user I expect it to finish within 992 ms: ceil(5 x 198.3 ms), the accepted median of test_globals_that_bypass_the_module_system_are_absent
    And it finishes within 992 ms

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
    # As a user I expect it to finish within 930 ms: ceil(5 x 185.9 ms), the accepted median of test_permission_is_per_module
    And it finishes within 930 ms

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
    # As a user I expect it to finish within 908 ms: ceil(5 x 181.4 ms), the accepted median of test_permission_is_decided_at_the_first_require_not_at_a_lookup
    And it finishes within 908 ms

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
    # As a user I expect it to finish within 945 ms: ceil(5 x 188.8 ms), the accepted median of test_an_allowed_module_loads_without_further_check_however_often
    And it finishes within 945 ms
