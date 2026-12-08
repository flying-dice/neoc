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
      local fs = require("@neoc/fs")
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
      local fs = require("@neoc/fs")
      fs.write("made.txt", "hi")
      print((fs.read("made.txt")))
      """
    When I run neoc run --allow @neoc/fs main.luau
    Then it exits with status 0
    And stdout is `hi`
    And the file `made.txt` contains `hi`

  # untyped: it deliberately reaches for what neoc and Lute do not offer: what is tested is that it is absent
  @ac-3
  @untyped
  Scenario: The globals Lute does not offer are absent and the ones it offers are there, with neoc's collectgarbage
    Given a file `main.luau` containing:
      """
      local removed = { "load", "loadstring", "dofile", "loadfile", "getfenv", "setfenv", "module", "io" }
      local present = {}
      for _, name in ipairs(removed) do
        if _G[name] ~= nil then present[#present + 1] = name end
      end
      if string.dump ~= nil then present[#present + 1] = "string.dump" end
      print("present:" .. table.concat(present, ","))
      local missing = {}
      for _, name in ipairs({ "coroutine", "table", "string", "math", "bit32", "buffer", "utf8", "os", "debug",
        "vector", "integer", "gcinfo", "newproxy", "require", "package", "print", "pcall", "collectgarbage" }) do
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

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @ac-3
  @untyped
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

  # untyped: it deliberately sets and reads globals the checker cannot know: what is tested is where they land
  @ac-3
  @untyped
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
      require("@neoc/http")
      print("http ok")
      require("@neoc/json")
      print("json ok")
      """
    When I run neoc run --allow @neoc/http main.luau
    Then it exits with status 1
    And stdout contains `http ok`
    And stdout does not contain `json ok`
    And stderr says `permission denied for module "@neoc/json"`

  @ac-5
  Scenario: Looking a module up asks nothing, requiring it decides
    Given a file `main.luau` containing:
      """
      print(package.preload["@neoc/fs"] == nil)
      print(package.loaded["@neoc/fs"])
      print("before")
      require("@neoc/fs")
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
      local first = require("@neoc/fs")
      for _ = 1, 50 do assert(require("@neoc/fs") == first) end
      local function again() return require("@neoc/fs") end
      assert(again() == first)
      print("same")
      """
    When I run neoc run --allow @neoc/fs --no-prompt main.luau
    Then it exits with status 0
    And stdout is `same`

  @ac-7
  Scenario: A script that shadows coroutine still uses the modules that wait
    Given a file `child.luau` containing:
      """
      return { double = function(n: number) return n * 2 end }
      """
    And a file `main.luau` containing:
      """
      coroutine = {}
      local task = require("@neoc/task")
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
      print("child doubled " .. tostring(select(2, (vm.create("./child") :: { double: (number) -> (number, number) }).double(21))))
      local csv = require("@neoc/csv")
      local row, rowErr = csv.rows("a,b\n1,2\n"):next()
      print("first row " .. tostring(row and row[1]) .. " " .. tostring(rowErr))
      """
    When I run neoc run --allow @neoc/task,@lute/task,@lute/vm,@neoc/csv --no-prompt main.luau
    Then it exits with status 0
    And stdout is:
      """
      waited true
      awaited 42 nil
      lute waited
      child doubled 42
      first row a nil
      """
