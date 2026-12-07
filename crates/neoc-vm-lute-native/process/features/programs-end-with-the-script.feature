Feature: The programs a script started end with it
  As someone running a script
  I want the programs a script started to end when the script stops waiting for them
  So that nothing it started is left running after it

  neoc's behaviour, where Lute v1.0.0 leaves such programs running (story 030 records the difference): a program ends
  when the script exits, when the run is interrupted, and when the coroutine waiting for it is closed; and a helper a
  program left behind, still writing to the output `run` was reading, is cut off once `run` has returned.

  @unix
  Scenario: exit ends the programs the script started
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local task = require("@lute/task")
      task.spawn(function()
      	process.system("echo $$ > sleeper.pid; exec sleep 300")
      end)
      task.wait(0.3)
      print("leaving")
      process.exit(0)
      """
    When I run neoc run --allow @lute/process,@lute/task main.luau
    Then it exits with status 0
    And stdout is `leaving`
    And the process whose id is in `sleeper.pid` has ended

  @unix
  Scenario: Closing the coroutine that waits for a program ends the program at once
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local task = require("@lute/task")
      local waiting = coroutine.create(function()
      	process.system("echo $$ > sleeper.pid; exec sleep 300")
      end)
      coroutine.resume(waiting)
      task.wait(0.3)
      coroutine.close(waiting)
      task.wait(0.3)
      print("still running:", process.system("kill -0 $(cat sleeper.pid) 2>/dev/null").ok)
      """
    When I run neoc run --allow @lute/process,@lute/task main.luau
    Then it exits with status 0
    And stdout is `still running:	false`

  @unix
  Scenario: Interrupting the run ends the program it waits for
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      process.system("echo $$ > sleeper.pid; echo started; exec sleep 300", { stdio = "inherit" })
      """
    When I start neoc run --allow @lute/process main.luau
    And it prints `started`
    And I send it SIGINT
    Then it ends within 10 seconds
    And it exits with status 130
    And the process whose id is in `sleeper.pid` has ended

  @unix
  Scenario: A helper a program left writing to its output is cut off once run returns
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local r = process.system("echo done; (while true; do echo more; sleep 0.05; done) & echo $! > helper.pid")
      print(r.ok, string.match(r.stdout, "^[^\n]*"))
      print("still writing:", process.system("sleep 0.5; kill -0 $(cat helper.pid) 2>/dev/null").ok)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	done
      still writing:	false
      """
