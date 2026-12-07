Feature: Wait for a program while the rest of the script goes on
  As a script author
  I want other tasks to keep running while one waits for a program
  So that a slow program does not stall the whole script

  Reference: Lute v1.0.0 `process.run` and `process.system` yield the calling thread until the program ends. The
  expected output is what Lute v1.0.0 prints for the same script.

  @unix
  Scenario: A task ticks while another waits for a program
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local task = require("@lute/task")
      task.spawn(function()
      	for i = 1, 3 do
      		task.wait(0.05)
      		print("tick " .. i)
      	end
      end)
      print(process.run({ "sh", "-c", "sleep 0.6; printf done" }).stdout)
      """
    When I run neoc run --allow @lute/process,@lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      tick 1
      tick 2
      tick 3
      done
      """
