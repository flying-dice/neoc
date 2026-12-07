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
  Scenario: The globals Lute does not offer are absent and the ones it offers are there
    Given a file `main.luau` containing:
      """
      local removed = { "load", "loadstring", "dofile", "loadfile", "getfenv", "setfenv", "module",
        "collectgarbage", "io" }
      local present = {}
      for _, name in ipairs(removed) do
        if _G[name] ~= nil then present[#present + 1] = name end
      end
      if string.dump ~= nil then present[#present + 1] = "string.dump" end
      print("present:" .. table.concat(present, ","))
      local missing = {}
      for _, name in ipairs({ "coroutine", "table", "string", "math", "bit32", "buffer", "utf8", "os", "debug",
        "vector", "integer", "gcinfo", "newproxy", "require", "package", "print", "pcall" }) do
        if _G[name] == nil then missing[#missing + 1] = name end
      end
      if coroutine.close == nil then missing[#missing + 1] = "coroutine.close" end
      print("missing:" .. table.concat(missing, ","))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is:
      """
      present:
      missing:
      """

  @ac-3
  Scenario: The built-ins are read-only as in Lute and a script's own globals are its own
    Given a file `main.luau` containing:
      """
      for _, write in { "string.extra = 1", "_G.extra = 1", "os.time = nil" } do
        local ok, err = pcall(function()
          if write == "string.extra = 1" then string.extra = 1 end
          if write == "_G.extra = 1" then _G.extra = 1 end
          if write == "os.time = nil" then (os :: any).time = nil end
        end)
        print(write .. " refused: " .. tostring(not ok and string.find(tostring(err), "readonly", 1, true) ~= nil))
      end
      mine = 7
      local saved = print
      print = function(value) saved("mine: " .. tostring(value)) end
      print(mine)
      print = saved
      package.path = "./?.luau"
      print(package.path)
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is:
      """
      string.extra = 1 refused: true
      _G.extra = 1 refused: true
      os.time = nil refused: true
      mine: 7
      ./?.luau
      """

  @ac-3
  Scenario: A module required by path has globals of its own, as in Lute
    Given a file `mod.luau` containing:
      """
      leaked = "from module"
      return { printer = type(print), mine = tostring(mine) }
      """
    And a file `main.luau` containing:
      """
      mine = "from main"
      local saved = print
      print = "shadowed"
      local seen = require("./mod")
      print = saved
      print("module sees print as " .. seen.printer .. " and mine as " .. seen.mine)
      print("main sees leaked as " .. tostring(leaked))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is:
      """
      module sees print as function and mine as nil
      main sees leaked as nil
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

  @ac-7
  Scenario: A script that shadows coroutine still uses the modules that wait
    Given a file `child.luau` containing:
      """
      return { double = function(n) return n * 2 end }
      """
    And a file `main.luau` containing:
      """
      coroutine = {}
      local task = require("std:task")
      local lute = require("@lute/task")
      local vm = require("@lute/vm")
      print("waited " .. tostring(task.wait(0) >= 0))
      local handle = task.spawn(function(n)
        task.wait(0)
        return n * 2
      end, 21)
      local value, err = handle:await()
      print("awaited " .. tostring(value) .. " " .. tostring(err))
      lute.wait(0)
      print("lute waited")
      print("child doubled " .. tostring(select(2, vm.create("./child").double(21))))
      local csv = require("lib:csv")
      local row, rowErr = csv.rows("a,b\n1,2\n"):next()
      print("first row " .. tostring(row and row[1]) .. " " .. tostring(rowErr))
      """
    When I run neoc run main.luau --allow std:task,@lute/task,@lute/vm,lib:csv --no-prompt
    Then it exits with status 0
    And stdout is:
      """
      waited true
      awaited 42 nil
      lute waited
      child doubled 42
      first row a nil
      """
