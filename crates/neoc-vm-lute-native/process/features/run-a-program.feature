Feature: Run a program and read what it wrote
  As a script author
  I want to run a program and read how it ended and what it wrote
  So that my script can use the tools already on the machine

  Reference: Lute v1.0.0 `process.run` (`definitions/process.luau`, `lute/process/src/process.cpp`). Each expected
  output is what Lute v1.0.0 prints for the same script.

  Background: the command lines below are POSIX shell, whatever shell the user has
    Given the environment variable `SHELL` is `/bin/sh`

  @unix
  Scenario: run gives how the program ended and what it wrote to each stream
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local r = process.run({ "sh", "-c", "echo out; echo err 1>&2; exit 4" })
      print(r.ok, r.exitcode, r.signal, (r.stdout:gsub("\n", "|")), (r.stderr:gsub("\n", "|")))
      r = process.run({ "true" })
      print(r.ok, r.exitcode, r.signal, "[" .. r.stdout .. "]", "[" .. r.stderr .. "]")
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	4	nil	out|	err|
      true	0	nil	[]	[]
      """

  @unix
  Scenario: The arguments reach the program as they are, with no shell between
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.run({ "printf", "[%s]", "two words", "$HOME", "*" }).stdout)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `[two words][$HOME][*]`

  # untyped: it passes numbers as arguments: Lute's types refuse it, and the runtime takes it as its text
  @unix
  @untyped
  Scenario: A number argument reaches the program as its text
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.run({ "printf", "[%s]", 42, 1.5 }).stdout)
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `[42][1.5]`

  @unix
  Scenario: A program that a signal ended says which signal, with exit code 0
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local r = process.run({ "sh", "-c", "kill -9 $$" })
      print(r.ok, r.exitcode, r.signal, typeof(r.signal))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `false	0	9	string`

  @unix
  Scenario: Windows line ends in what the program wrote are read as plain line ends
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local r = process.run({ "printf", "one\\r\\ntwo\\rthree" })
      print((r.stdout:gsub("\r", "<CR>")))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      one
      two<CR>three
      """

  @unix
  Scenario: run returns when the program ends, though a helper it left running still holds its output
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local started = os.time()
      local r = process.system("echo done; sleep 30 & echo $! > helper.pid")
      print(r.ok, (r.stdout:gsub("\n", "|")), os.time() - started < 10)
      process.system("kill $(cat helper.pid)")
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `true	done|	true`

  @unix
  Scenario: A program that cannot be found is refused in Lute's words
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(pcall(process.run :: ({ string }) -> unknown, { "neoc-no-such-program" }))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `false	Failed to spawn process: no such file or directory`

  @unix
  Scenario: A program runs though neoc was started with SIGCHLD ignored
    neoc handles `SIGCHLD` before it starts its first program, as libuv does, so the system keeps the program for neoc
    to reap. Lute v1.0.0 prints the same in its image, started the same way. (On Linux an ignored `SIGCHLD` has the
    system reap each child itself; that is the case this guards.)

    Given a copy of neoc at `bin/neoc`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local r = process.run({ "sh", "-c", "echo hi" })
      print(r.ok, r.exitcode, r.stdout)
      """
    When I run /usr/bin/env perl -e '$SIG{CHLD} = "IGNORE"; exec @ARGV or die $!' bin/neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	0	hi
      """

  @linux @needs-docker
  Scenario: A program runs where the system refuses waitid, as under Lute
    A sandbox may refuse `waitid` and allow the ordinary wait for a child. neoc waits for a program in `waitid`
    without reaping it; refused, it looks whether the program has ended instead. Lute (libuv) never calls `waitid`.
    Both run in Lute's image under a seccomp filter that refuses the call.

    Given the environment variable `NEOC_ALLOW` is `@lute/process`
    And the container's system refuses the call `waitid`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local r = process.run({ "sh", "-c", "sleep 0.1; echo hi; exit 3" })
      print(r.ok, r.exitcode, r.stdout)
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is `false	3	hi`

  @linux @needs-docker
  Scenario: A program whose end the system will not report fails the call once it has ended
    A sandbox that refuses the ordinary wait for a child (`wait4`) leaves no way to read how a program ended. neoc
    waits in `waitid` until the program has ended, then fails the call in Lute's `Process error` words, with libuv's
    text for the refusal, so no program runs on behind the failed call (story 024). The call lasts as long as the program,
    and the script looks at once, so a call that returned while the program still ran would show it running. Lute v1.0.0 crashes here instead (status 133
    in its image), a Lute bug: `.issues/lute/a-refused-wait4-crashes-process-run.md`. So neoc runs alone, in Lute's
    image, under a seccomp filter that refuses the call, and nothing is compared with Lute. The program is `sleep`
    itself, not a shell: a shell that starts `sleep` cannot wait for it under the same filter, and leaves it behind.

    Given the environment variable `NEOC_ALLOW` is `@lute/process,@lute/fs`
    And the container's system refuses the call `wait4`
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local process = require("@lute/process")
      -- how many programs besides neoc, the container's first process, still run (a zombie has ended)
      local function running()
      	local count = 0
      	for _, entry in fs.listdir("/proc") do
      		if string.match(entry.name, "^%d+$") and entry.name ~= "1" then
      			local read, stat = pcall(function()
      				local file = fs.open("/proc/" .. entry.name .. "/stat")
      				local text = fs.read(file)
      				fs.close(file)
      				return text
      			end)
      			if read and string.match(stat, "%) (%a)") ~= "Z" then
      				count += 1
      			end
      		end
      	end
      	return count
      end
      print("running before:", running())
      local started = os.time()
      print(pcall(process.run :: ({ string }) -> unknown, { "sleep", "3" }))
      print("ran to its end:", os.time() - started >= 2)
      print("running after:", running())
      """
    When neoc runs the script `main.luau` in Lute's image
    Then it exits with status 0
    And stdout is:
      """
      running before:	0
      false	Process error: operation not permitted
      ran to its end:	true
      running after:	0
      """

  @linux @needs-docker
  Scenario: A program whose end the system will neither report nor wait for is killed when the call fails
    Where the sandbox refuses `waitid` too, neoc cannot wait for the program to end: the call fails at once, in the
    same words, and neoc kills the program, so it does not run on behind the failed call (story 024). Lute crashes
    here too (`.issues/lute/a-refused-wait4-crashes-process-run.md`), so neoc runs alone.

    Given the environment variable `NEOC_ALLOW` is `@lute/process,@lute/fs,@lute/task`
    And the container's system refuses the call `wait4`
    And the container's system refuses the call `waitid`
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local process = require("@lute/process")
      local task = require("@lute/task")
      -- how many programs besides neoc, the container's first process, still run (a zombie has ended)
      local function running()
      	local count = 0
      	for _, entry in fs.listdir("/proc") do
      		if string.match(entry.name, "^%d+$") and entry.name ~= "1" then
      			local read, stat = pcall(function()
      				local file = fs.open("/proc/" .. entry.name .. "/stat")
      				local text = fs.read(file)
      				fs.close(file)
      				return text
      			end)
      			if read and string.match(stat, "%) (%a)") ~= "Z" then
      				count += 1
      			end
      		end
      	end
      	return count
      end
      print(pcall(process.run :: ({ string }) -> unknown, { "sleep", "300" }))
      local left = running()
      for _ = 1, 100 do
      	if left == 0 then
      		break
      	end
      	task.wait(0.05)
      	left = running()
      end
      print("running after:", left)
      """
    When neoc runs the script `main.luau` in Lute's image
    Then it exits with status 0
    And stdout is:
      """
      false	Process error: operation not permitted
      running after:	0
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: run refuses what is not a non-empty list of strings, in Lute's words
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(pcall(process.run, "echo hi"))
      print(pcall(process.run, {}))
      print(pcall(process.run, { "" }))
      print(pcall(process.run, { "echo", {} }))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	process.run expects a table of arguments as the first parameter
      false	process.run requires a non-empty table of arguments
      false	process.run requires a non-empty command as the first argument
      false	invalid argument #-1 to 'run' (string expected, got table)
      """
