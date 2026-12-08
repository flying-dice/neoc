Feature: Collect garbage and read the heap's size
  As a script author
  I want to run a full garbage collection and read how much memory my script holds
  So that I can watch my script's memory and settle the heap before I measure it

  Reference: `collectgarbage` of Luau's command line (`CLI/src/Repl.cpp` at the Luau revision Lute v1.0.0 pins,
  `4ca11dbc`), the only `collectgarbage` Luau has. Lute v1.0.0 has none: its `setupState` opens Luau's libraries, and
  Luau's VM has no `collectgarbage`. neoc offers it beyond Lute, by decision 038 of neoc's requirements
  (`crates/neoc/requirements/decisions/038-collectgarbage-is-offered-beyond-lute.md`), so every scenario here but the
  last is `@neoc-only`. The last runs the same script on the pinned Lute (v1.0.0's release binary, digest-checked by
  `scripts/lute.sh`) and pins its answer. If a later pin of Lute gains `collectgarbage`, that scenario fails, and
  neoc follows Lute's options. The count varies from run to run, so its scenarios check its kind and not its value.

  @neoc-only
  Scenario: A collection runs by default and returns nothing
    Given a file `main.luau` containing:
      """
      print(typeof(collectgarbage))
      print(select("#", collectgarbage()))
      print(select("#", collectgarbage("collect")))
      print(select("#", (collectgarbage :: (string, number, number) -> ())("collect", 1, 2)))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is:
      """
      function
      0
      0
      0
      """

  @neoc-only
  Scenario: A collection frees what nothing refers to any more
    Given a file `main.luau` containing:
      """
      local weak = setmetatable({}, { __mode = "v" })
      local function keepWeakly()
      	weak.value = {}
      end
      keepWeakly()
      print("before:", weak.value ~= nil)
      collectgarbage()
      print("after collectgarbage():", weak.value == nil)
      keepWeakly()
      collectgarbage("collect")
      print("after collectgarbage(\"collect\"):", weak.value == nil)
      local kept = {}
      weak.value = kept
      collectgarbage()
      print("still referred to:", weak.value == kept)
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is:
      """
      before:	true
      after collectgarbage():	true
      after collectgarbage("collect"):	true
      still referred to:	true
      """

  @neoc-only
  Scenario: The count is the heap's size in whole KiB, as gcinfo gives it
    Given a file `main.luau` containing:
      """
      local count = collectgarbage("count")
      print(typeof(count), count > 0, count == math.floor(count))
      local held = table.create(100000, 0)
      print(collectgarbage("count") > count)
      held = nil
      collectgarbage()
      print(math.abs(collectgarbage("count") - gcinfo()) <= 1)
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is:
      """
      number	true	true
      true
      true
      """

  # untyped: it passes options Luau's collectgarbage does not have, to see them refused
  @neoc-only
  @untyped
  Scenario: An option Luau's collectgarbage does not have is refused in its words
    Given a file `main.luau` containing:
      """
      print(pcall(collectgarbage, "step"))
      print(pcall(collectgarbage, 1))
      print(pcall(collectgarbage, true))
      print(pcall(function()
        collectgarbage("stop")
      end))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	collectgarbage must be called with 'count' or 'collect'
      false	collectgarbage must be called with 'count' or 'collect'
      false	invalid argument #1 to 'collectgarbage' (string expected, got boolean)
      false	./main.luau:5: collectgarbage must be called with 'count' or 'collect'
      """

  @neoc-only
  Scenario: The built-in is read-only and a script's own global shadows it
    Given a file `main.luau` containing:
      """
      print(pcall(function()
        _G.collectgarbage = nil
      end))
      collectgarbage = function()
        return "mine"
      end
      print(collectgarbage())
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	./main.luau:2: attempt to modify a readonly table
      mine
      """

  @neoc-only
  Scenario: A worker collects as its script does
    Given a file `main.luau` containing:
      """
      local thread = require("@neoc/thread")
      local worker = assert(thread.spawn("collectgarbage() return typeof(collectgarbage('count'))"))
      print((worker:await()))
      """
    When I run neoc run --allow @neoc/thread main.luau
    Then it exits with status 0
    And stdout is `number`

  @needs-lute
  Scenario: The pinned Lute has no collectgarbage, the difference decision 038 records
    Given a file `main.luau` containing:
      """
      print(typeof(collectgarbage))
      print(pcall(function()
        return collectgarbage("count")
      end))
      """
    When the pinned Lute runs `main.luau`
    Then it exits with status 0
    And stdout is:
      """
      nil
      false	./main.luau:3: attempt to call a nil value
      """
