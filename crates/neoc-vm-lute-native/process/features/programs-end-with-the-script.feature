Feature: The programs a script started end with it
  As someone running a script
  I want the programs a script started to end when the script stops waiting for them
  So that nothing it started is left running after it

  neoc's behaviour, where Lute v1.0.0 leaves such programs running (story 030 records the difference): a program ends
  when the script exits, when the run is interrupted, and when the coroutine waiting for it is closed; and a helper a
  program left behind, still writing to the output `run` was reading, is cut off once `run` has returned.

  Background: the command lines below are POSIX shell, whatever shell the user has
    Given the environment variable `SHELL` is `/bin/sh`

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
    The script looks while it still runs, so the end of the run, which ends the program too, cannot pass for the
    close. A program that has ended and is not reaped yet (a zombie) is not running.

    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local task = require("@lute/task")
      local function running(pid: string?)
      	return pid ~= nil and process.system("ps -o stat= -p " .. pid .. " | grep -qv Z").ok
      end
      local waiting = coroutine.create(function()
      	process.system("echo $$ > sleeper.pid; exec sleep 300")
      end)
      print("resumed:", (coroutine.resume(waiting)))
      local pid
      for _ = 1, 100 do
      	pid = string.match(process.system("cat sleeper.pid 2>/dev/null").stdout, "^%d+")
      	if running(pid) then break end
      	task.wait(0.05)
      end
      print("running before the close:", running(pid))
      coroutine.close(waiting)
      local ended = false
      for _ = 1, 100 do
      	ended = not running(pid)
      	if ended then break end
      	task.wait(0.05)
      end
      print("ended after the close:", ended)
      """
    When I run neoc run --allow @lute/process,@lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      resumed:	true
      running before the close:	true
      ended after the close:	true
      """
    And the process whose id is in `sleeper.pid` has ended

  @unix
  Scenario: Interrupting the run ends the program it waits for
    A regression test: when the kill waited for the reap, inside the engine's shutdown, the waiting call saw the
    program end and the script finished first, and the interrupted run exited 0, not 130.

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
    The helper is an orphan once its shell ends: where nothing reaps orphans (the first process of a container) it
    stays a zombie, which has ended. `ps` must name its state, so a `ps` that cannot fails the scenario.

    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local r = process.system("echo done; (while true; do echo more; sleep 0.05; done) & echo $! > helper.pid")
      print(r.ok, string.match(r.stdout, "^[^\n]*"))
      local state = process.system("sleep 0.5; ps -o stat= -p $(cat helper.pid) 2>&1").stdout
      print("still writing:", state ~= "" and not string.match(state, "^%s*Z"))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	done
      still writing:	false
      """
