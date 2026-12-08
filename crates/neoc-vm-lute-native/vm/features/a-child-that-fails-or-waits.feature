Feature: A child's function that raises or waits answers the call
  As a script author
  I want a call of a child's function to answer when the function raises or waits
  So that my script gets the error or the result instead of waiting for ever

  Reference: neoc's own behaviour. In Lute v1.0.0 a call of a child VM's function is answered only when the function
  returns: one that raises leaves the caller waiting for ever (the error is reported in the child), and one that waits
  never answers (`.issues/lute/a-child-function-that-raises-or-waits-never-answers.md`). A script that works under Lute
  never meets either, so these scenarios are neoc's, not compared with Lute (`@neoc-only`).

  # .issues/lute/a-child-function-that-raises-or-waits-never-answers.md
  @neoc-only
  Scenario: A function that raises fails the call with its message
    A string is the message as it was raised; a value that is not a string reads `async function errored`.

    Given a file `child.luau` containing:
      """
      return {
      	text = function()
      		error("boom", 0)
      	end,
      	table = function()
      		error({ code = 1 })
      	end,
      	number = function()
      		error(7)
      	end,
      	fine = function()
      		return "fine"
      	end,
      }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child") :: { text: () -> (), table: () -> (), number: () -> (), fine: () -> string }
      print(pcall(child.text))
      print(pcall(child.table))
      print(pcall(child.number))
      print(pcall(child.fine))
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      false	boom
      false	async function errored
      false	./child.luau:9: 7
      true	fine
      """
    And stderr is empty

  # .issues/lute/a-child-function-that-raises-or-waits-never-answers.md
  @neoc-only
  Scenario: Calls into a child overlap while they wait
    A short call made second answers before a long one made first, since each runs on a thread of the child's own.

    Given a file `child.luau` containing:
      """
      local task = require("@lute/task")
      return {
      	after = function(tag, seconds)
      		task.wait(seconds)
      		return tag
      	end,
      }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local task = require("@lute/task")
      local child = vm.create("./child") :: { after: (tag: string, seconds: number) -> (string, number, string) }
      local order = {}
      task.spawn(function()
      	table.insert(order, (select(3, child.after("long", 0.3))))
      end)
      task.spawn(function()
      	table.insert(order, (select(3, child.after("short", 0.05))))
      end)
      while #order < 2 do
      	task.wait(0.01)
      end
      print(table.concat(order, ","))
      """
    When I run neoc run --allow @lute/vm --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `short,long`
