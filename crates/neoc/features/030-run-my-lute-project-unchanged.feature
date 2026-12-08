# untyped: its scripts are written as a Lute project's are, unchanged, wrong calls and failures included: what is tested is that neoc runs them as Lute does
@story-030
@untyped
Feature: Run my Lute project on neoc unchanged
  As a Lute user
  I want to run my project's scripts with neoc without changing their source
  So that I can switch runtimes and keep my code

  Story: [030 Run my Lute project on neoc unchanged](../requirements/stories/030-run-my-lute-project-unchanged.md)

  The goal, since decision 032, is that 25 of Lute's 26 test files at the pinned release (v1.0.0) pass on neoc, and
  that `std/luau` passes every case but its three `typeofModule` cases, which decision 032 leaves unbuilt. This
  feature holds the criteria as checks. Lute itself is the independent oracle: its test files come from its own
  checkout, and where a script is compared with `lute run`, Lute runs it from its own Docker image, pinned by tag and
  digest (`ghcr.io/luau-lang/lute:1.0.0`), so the expected output is never produced by neoc.

  Criterion 1 (one command runs the 26 files) is the scoreboard, `scripts/lute.sh run scripts/lute-tests.luau`, a Luau
  script run by the pinned Lute (v1.0.0's release binary, checked against its digest), so neoc never judges itself; the
  scenarios below check what it promises, over its own fixtures, including the expected gap it allows
  (`scripts/lute-tests.gaps.json` lists exactly the three `typeofModule` cases), and that it runs unchanged on neoc
  with the same result. Criterion 2 (the files pass) is the outline over Lute's test files: a
  file is added as a row when it turns green, so the rows are the files that pass today (25 of 26), and the scenario
  for `std/luau` pins its gap: a case that starts failing, or a `typeofModule` case that starts passing, fails it.
  Criterion 3 (the same output and exit status as `lute run`) is the outlines over example scripts, each run under
  neoc and under Lute, and the scenarios per `@lute` module after them: each runs a script whose expected output is
  what Lute v1.0.0 printed for the same script, run as `./main.luau`, when the scenario was written (checked again
  whenever its script changes), so they run without Docker.

  Where the two runtimes differ, the example is not rewritten to hide it. Step 13 of story 030 closed the differences
  found so far (the naming of a script run by a bare name, `@batteries` from a script, the uncaught error's report,
  the `@lute/net`, `@lute/vm`, `@lute/crypto` and `@lute/time` wordings, a script's arguments
  after its path); each has a scenario below that compares the whole of stdout and stderr with Lute's image. Those
  left, kept out of the rows and scripts, are story 030's known differences:
  - in an uncaught error's stacktrace, a native function of a `@lute` module that raised is `[C]` on neoc, where Lute
    names it (`[C] function open`);
  - `@lute/net`: how many milliseconds a refused connection took is the machine's, so that scenario compares the
    message with the number taken out;
  - a module file that cannot be read: Lute reads it as empty and complains of its return value, neoc says it could not
    read the module and why (`.issues/lute/an-unreadable-module-is-read-as-empty.md`).

  # AC 1: one command runs the test files and says which pass, with the count

  @ac-1 @needs-lute
  Scenario: The scoreboard says which files pass and which fail, with the count
    When I check the Lute scoreboard on its own fixtures with `std/`
    Then it exits with status 1
    And stdout contains `PASS  std/pass.test.luau`
    And stdout contains `FAIL  std/fail.test.luau  fixture.fails on purpose`
    And stdout contains `Passing: 1 / 2`

  @ac-1 @needs-lute
  Scenario: The scoreboard exits 0 when every selected file passes
    When I check the Lute scoreboard on its own fixtures with `std/pass`
    Then it exits with status 0
    And stdout contains `Passing: 1 / 1`

  @ac-1 @needs-lute
  Scenario: The scoreboard exits non-zero when fewer files pass than the floor
    When I check the Lute scoreboard on its own fixtures with `--at-least 2 std/`
    Then it exits with status 1
    And stdout contains `Passing: 1 / 2`
    And stdout contains `Regression: 1 pass, fewer than the floor of 2`

  @ac-1 @needs-lute
  Scenario: The scoreboard exits 0 at its floor and says when to raise it
    When I check the Lute scoreboard on its own fixtures with `--at-least 0 std/pass`
    Then it exits with status 0
    And stdout contains `raise scripts/lute-tests.floor to 1`

  @ac-1 @needs-lute
  Scenario: The scoreboard exits non-zero at its floor when a file fails
    When I check the Lute scoreboard on its own fixtures with `--at-least 1 std/`
    Then it exits with status 1
    And stdout contains `Passing: 1 / 2`
    And stdout contains `Regression: 1 file fails: std/fail.test.luau`

  @ac-1 @needs-lute
  Scenario: The scoreboard exits non-zero at its floor when a file with an expected gap fails outside it
    When I check the Lute scoreboard on its own fixtures with `--at-least 0 batteries/gapmore`
    Then it exits with status 1
    And stdout contains `Regression: 1 file fails: batteries/gapmore.test.luau`

  @ac-1 @needs-lute
  Scenario: A file that fails only the cases its expected gap lists meets the goal
    When I check the Lute scoreboard on its own fixtures with `batteries/gap.test`
    Then it exits with status 0
    And stdout contains `GAP   batteries/gap.test.luau  fails only its expected gap (fixture gap): gap.is not built`
    And stdout contains `Passing: 0 / 1`
    And stdout contains `Expected gaps: 1 (batteries/gap.test.luau); every other case passes`

  @ac-1 @needs-lute
  Scenario: A file that fails a case outside its expected gap still fails, naming that case
    When I check the Lute scoreboard on its own fixtures with `batteries/gapmore`
    Then it exits with status 1
    And stdout contains `FAIL  batteries/gapmore.test.luau  fails outside its expected gap: gapmore.regressed`

  @ac-1 @needs-lute
  Scenario: A case of an expected gap that now passes is reported, so the gap can be removed
    When I check the Lute scoreboard on its own fixtures with `batteries/gapstale`
    Then it exits with status 0
    And stdout contains `stale gap: remove from scripts/lute-tests.fixtures/gaps.json, these now pass: gapstale.was built since`

  @ac-1 @needs-lute
  Scenario: The scoreboard runs unchanged on neoc and says what it says on Lute
    When I check the Lute scoreboard on its own fixtures with `--timeout 1 /`, under Lute and under neoc
    Then both exit with status 1
    And both print the same, non-empty stdout
    And stdout contains `FAIL  lute/hang.test.luau  timed out after 1s`
    And stdout contains `PASS  lute/hang_next.test.luau`
    And stdout contains `Passing: 2 / 7`

  # AC 2: Lute's own test files pass on neoc. Running the complete std and batteries
  # suites as targets on both runtimes is the additional goal in story 037.

  @ac-2
  Scenario Outline: Lute's own test file passes on neoc
    When I check Lute's test file `<file>` on neoc
    Then it exits with status 0
    And Lute's reporter shows every case passed

    Examples: the files that pass today; add a row when a file turns green
      | file                             |
      | batteries/base64.test            |
      | batteries/cli.test               |
      | batteries/collections/deque.test |
      | batteries/difftext.test          |
      | batteries/glob.test              |
      | batteries/toml.test              |
      | lute/crypto.test                 |
      | lute/net.test                    |
      | lute/task.test                   |
      | lute/vm.test                     |
      | std/fs.test                      |
      | std/io.test                      |
      | std/json.test                    |
      | std/net.test                     |
      | std/path/path.posix.test         |
      | std/path/path.win32.test         |
      | std/process.test                 |
      | std/stringext.test               |
      | std/syntax/parser.test           |
      | std/syntax/printer.test          |
      | std/syntax/query.test            |
      | std/syntax/utils.test            |
      | std/tableext.test                |
      | std/test.test                    |
      | std/time.test                    |

  @ac-2
  Scenario: Lute's std/luau test file passes every case but the typeofModule cases decision 032 leaves unbuilt
    When I check Lute's test file `std/luau.test` on neoc
    Then it exits with status 1
    And Lute's reporter shows these cases failed, and no others:
      """
      LuauTypeofModuleSuite.typeofModuleReturnsTable
      LuauTypeofModuleSuite.typeofModuleReturnsTypepackWithMultipleValues
      LuauTypeofModuleSuite.typeofModuleReturnsTypepackWithVariadicTail
      """
    And Lute's reporter shows 6 cases passed

  # AC 3: the same output and exit status as `lute run`

  @ac-3 @needs-docker
  Scenario Outline: A script of only @std modules prints the same and exits the same under neoc as under Lute
    Given the example script `<script>` from the Lute compatibility examples
    When I compare the script `<script>` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

    Examples:
      | script         |
      | json.luau      |
      | stringext.luau |
      | tableext.luau  |

  @ac-3 @needs-docker
  Scenario Outline: A script that uses an @lute module prints the same and exits the same under neoc as under Lute
    Given the environment variable `NEOC_ALLOW` is `<modules>`
    And the example script `<script>` from the Lute compatibility examples
    When I compare the script `<script>` under neoc and under Lute with arguments `<arguments>`
    Then both exit with status <status>
    And both print the same, non-empty stdout
    And both print the same stderr

    Examples:
      | script       | modules                       | arguments    | status |
      | fs.luau      | @lute/fs                      |              | 0      |
      | time.luau    | @lute/time                    |              | 0      |
      | crypto.luau  | @lute/crypto                  |              | 0      |
      | args.luau    | @lute/process                 | one "two 2"  | 0      |
      | process.luau | @lute/process                 |              | 3      |
      | path.luau    | @lute/process,@lute/system    |              | 0      |
      | task.luau    | @lute/task                    |              | 0      |
      | net.luau     | @lute/net                     |              | 0      |
      | luau.luau    | @lute/luau,@lute/process      |              | 0      |

  # @lute-bug: pins neoc's behaviour where Lute is buggy. Lute v1.0.0 can end a run early at a call of a child VM's
  # function (status 0 with the rest of its output lost, or a trap), so a live run of Lute is not a reference that
  # holds: the text below was recorded from Lute's complete runs, and neoc must print all of it, every time.
  # .issues/lute/a-child-vm-call-can-end-the-run-early.md
  @ac-3 @lute-bug
  Scenario: A child VM made with @lute/vm answers as Lute's complete run does
    Given the environment variable `NEOC_ALLOW` is `@lute/vm`
    And the example script `vm.luau` from the Lute compatibility examples
    And the example script `vm-child.luau` from the Lute compatibility examples
    When I run neoc run --no-prompt vm.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      list	3	3
      1	2	3
      in the child VM	3
      """
    And stderr is empty

  @ac-3 @needs-docker
  Scenario: An uncaught error prints as Lute prints it: the message, stacktrace: and the frames
    Given the example script `uncaught-error.luau` from the Lute compatibility examples
    When I compare the script `uncaught-error.luau` under neoc and under Lute with arguments ``
    Then both exit with status 1
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: An uncaught error lists the script's frames as Lute does, named functions and inlined ones alike
    Given a file `mod.luau` containing:
      """
      local M = {}
      function M.fail(x)
      	local y = x + 1
      	error("bad " .. y)
      end
      return M
      """
    And a file `main.luau` containing:
      """
      local m = require("./mod")
      local T = {}
      function T.go(x) return m.fail(x) end
      function T:meth(x) return T.go(x) end
      local function outer() return T:meth(3) end
      print("start")
      outer()
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 1
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: A module that raises at its top level adds its own frames to the message, as Lute's require does
    Given a file `mod.luau` containing:
      """
      local x = {}
      error("top level " .. #x)
      return x
      """
    And a file `main.luau` containing:
      """
      print(pcall(function() return require("./mod") end))
      print("then uncaught")
      require("./mod")
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 1
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: A require that cannot be resolved, uncaught, prints as under Lute
    Given a file `main.luau` containing:
      """
      print("before")
      require("./missing")
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 1
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: Every argument after the script, neoc's flags and -- included, is the script's own, in ... and in process.args, as under Lute
    Given the environment variable `NEOC_ALLOW` is `@lute/process`
    And a file `main.luau` containing:
      """
      print(select("#", ...), ...)
      print(table.concat(require("@lute/process").args, "|"))
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments `--flag a -A --allow b.luau -h -- --help -e x --no-prompt`
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: A script sees no frame of neoc's below its main chunk, as under Lute
    Given a file `main.luau` containing:
      """
      local function check(x) if not x then error("bad arg", 2) end end
      local function use() check(false) end
      print(pcall(use))
      print(pcall(function() error("top level", 2) end))
      print(debug.traceback("tb"))
      print("L2", debug.info(2, "sl"))
      local function depth(n) return if debug.info(n, "l") then depth(n + 1) else n end
      print("levels", depth(1))
      check(false)
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 1
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: A stack overflow in the main script lists as many frames as under Lute
    Given a file `main.luau` containing:
      """
      local function deeper(n)
      	return deeper(n + 1) + 1
      end
      print("start")
      deeper(1)
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 1
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: A failed assert carries the caller's position, as Luau's does
    Given a file `main.luau` containing:
      """
      local function check(v) assert(v, "assertion msg") end
      print(pcall(check, false))
      print(pcall(assert, false))
      print(pcall(function() assert(false, 42) end))
      print(pcall(function() assert(nil) end))
      assert(false)
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 1
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: A script run by a bare name, and the files it requires, are named as Lute names them
    Given a file `sub/mod.luau` containing:
      """
      return {
      	where = function()
      		return debug.info(1, "s")
      	end,
      	fail = function()
      		error("failed here")
      	end,
      }
      """
    And a file `main.luau` containing:
      """
      local sub = require("./sub/mod")
      print(debug.info(1, "s"), sub.where())
      print(pcall(sub.fail))
      print(pcall(function() error("in main") end))
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: @batteries is not a valid alias for a script, as under Lute, unless its configuration defines it
    Given a file `main.luau` containing:
      """
      print(pcall(require, "@batteries/base64"))
      print(pcall(function() return require("@batteries/base64") end))
      print(require("./tools/use"))
      """
    And a file `tools/.luaurc` containing:
      """
      {"aliases": {"batteries": "./mine"}}
      """
    And a file `tools/mine/base64.luau` containing:
      """
      return "my own batteries"
      """
    And a file `tools/use.luau` containing:
      """
      return require("@batteries/base64")
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: Code that only names itself after Lute's library cannot reach @batteries, as under Lute
    Given the environment variable `NEOC_ALLOW` is `@lute/luau`
    And a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local code = luau.compile("return require('@batteries/base64')")
      print(pcall(luau.load(code, "@@std/x")))
      print(pcall(luau.load(code, "@@batteries/x")))
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  # Lute reads a module file it may not read as empty and then complains that it returned nothing; neoc says it could not
  # read the module, and why, and does not call it missing. Not compared with Lute: see
  # `.issues/lute/an-unreadable-module-is-read-as-empty.md`. The file is made unreadable by removing its permissions, so
  # a user who bypasses file modes (root, as in many Linux containers) fails the "cannot be read" step with a message
  # saying so; GitHub's Ubuntu runner is not root, so CI runs it.
  @ac-3 @unix
  Scenario: A module file that cannot be read is named, with the reason, and is not called missing
    Given a file `secret.luau` containing:
      """
      return "secret"
      """
    And the file `secret.luau` cannot be read
    And a file `main.luau` containing:
      """
      print(pcall(function() return require("./secret") end))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is `false	could not read module "./secret.luau": permission denied`

  # neoc's deliberate difference from Lute: Lute v1.0.0 starts a wait's libuv timer before it yields, so a wait where
  # the script may not yield fails but leaves the timer running, and a script that catches the error does not end until
  # it fires; neoc lets go of the wait when its yield is refused. Not compared with Lute: see
  # `.issues/lute/a-wait-that-cannot-yield-leaves-its-timer-running.md`. The child is timed from a parent on the
  # monotonic clock; 2 s is far from both a run that ends at once and the wait's 5 s.
  @ac-3 @lute-bug
  Scenario: A wait that cannot yield fails as Lute's does, and a script that catches it ends at once
    Given the environment variable `NEOC_ALLOW` is `@lute/process,@lute/task,@lute/time`
    And a file `child.luau` containing:
      """
      local task = require("@lute/task")
      print(pcall(table.sort, { 3, 1, 2 }, function(a, b)
      	task.wait(5)
      	return a < b
      end))
      """
    And a file `parent.luau` containing:
      """
      local process = require("@lute/process")
      local time = require("@lute/time")
      local started = time.now()
      local child = process.run({ process.execPath(), "child.luau" })
      local took = time.since(started)
      print(child.exitcode, (child.stdout:gsub("\n", "")))
      print(if took < 2 then "ended well before the wait's 5 s" else `still running after {took} s`)
      """
    When I run neoc run --no-prompt parent.luau
    Then it exits with status 0
    And stdout is:
      """
      0	false	attempt to yield across metamethod/C-call boundary
      ended well before the wait's 5 s
      """

  # @lute-bug: pins neoc's behaviour where Lute is buggy. Lute v1.0.0 can end a run early at a call of a child VM's
  # function (status 0 with the rest of its output lost, or a trap), so a live run of Lute is not a reference that
  # holds: the text below was recorded from Lute's complete runs, and neoc must print all of it, every time.
  # .issues/lute/a-child-vm-call-can-end-the-run-early.md
  @ac-3 @lute-bug
  Scenario: A function of a child VM answers with its arguments and then its results, as Lute's complete run does
    Given the environment variable `NEOC_ALLOW` is `@lute/vm`
    And a file `child.luau` containing:
      """
      return {
      	add = function(a, b)
      		return a + b
      	end,
      	bump = function(t)
      		t.n += 1
      		return "bumped"
      	end,
      	none = function() end,
      }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child")
      print(child.add(2, 3))
      local given, said = child.bump({ n = 1 })
      print(given.n, said)
      local t = setmetatable({ n = 1 }, { __index = { kind = "mine" } })
      local same, again = child.bump(t)
      print(rawequal(same, t), same.kind, t.n, again)
      print(select("#", child.none(7, 8)), select("#", child.none()))
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      2	3	5
      1	bumped
      true	mine	1	bumped
      2	0
      """
    And stderr is empty

  # @lute-bug: as above (.issues/lute/a-child-vm-call-can-end-the-run-early.md); the call is the one a live comparison
  # of the vm.create errors used to make.
  @ac-3 @lute-bug
  Scenario: A child VM's function called with no arguments answers its result alone, as Lute's complete run does
    Given the environment variable `NEOC_ALLOW` is `@lute/vm`
    And a file `child.luau` containing:
      """
      return { ok = function() return true end }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      print(vm.create("./child").ok())
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      true
      """
    And stderr is empty

  @ac-3 @needs-docker
  Scenario: @lute/vm refuses a module it cannot require, and a call it has no script to require from, as Lute does
    Given the environment variable `NEOC_ALLOW` is `@lute/vm`
    And a file `child.luau` containing:
      """
      return { ok = function() return true end }
      """
    And a file `bad.luau` containing:
      """
      local x = 1
      error("top " .. x)
      return {}
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      print(pcall(function() return vm.create("./missing") end))
      print(pcall(function() return vm.create("./bad") end))
      print(pcall(function() return vm.create("./child.luau") end))
      print(pcall(vm.create, "./child"))
      print(pcall(vm.create))
      """
    When I compare the script `./main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: @lute/net words a refused connection and a name that does not resolve as Lute's curl does
    Given the environment variable `NEOC_ALLOW` is `@lute/net`
    And a file `main.luau` containing:
      """
      local net = require("@lute/net")
      -- how long the attempt took differs from run to run: the shape of the message is compared
      local function shape(ok, message)
      	return ok, (string.gsub(message, "after %d+ ms", "after <n> ms"))
      end
      print(shape(pcall(net.client.request, "http://127.0.0.1:1/")))
      print(shape(pcall(net.client.request, "http://localhost:1/path")))
      print(shape(pcall(net.client.request, "127.0.0.1:1")))
      print(shape(pcall(net.client.request, "http://nothere.invalid/")))
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: @lute/crypto takes a number where it takes a string, as its string form, as under Lute
    Given the environment variable `NEOC_ALLOW` is `@lute/crypto`
    And a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local function hex(b)
      	local out = {}
      	for i = 0, buffer.len(b) - 1 do
      		table.insert(out, string.format("%02x", buffer.readu8(b, i)))
      	end
      	return table.concat(out)
      end
      print(pcall(function() return hex(crypto.digest(crypto.hash.md5, 1)) end))
      print(pcall(function() return hex(crypto.digest(crypto.hash.sha256, 1.5)) end))
      print(pcall(function() return buffer.tostring(crypto.secretbox.open(crypto.secretbox.seal(12))) end))
      print(pcall(crypto.password.verify, buffer.create(128), 7))
      print(pcall(crypto.digest, crypto.hash.md5, true))
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: @lute/time words a missing argument and a wrong one as Lute does
    Given the environment variable `NEOC_ALLOW` is `@lute/time`
    And a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      print(pcall(duration.minutes))
      print(pcall(duration.create, 1))
      print(pcall(time.since))
      print(pcall(time.since, duration.seconds(1)))
      print(pcall(duration.seconds, time.now()))
      print(pcall(function() return duration.seconds(1) * duration.seconds(1) end))
      print(pcall(function() return time.now() - duration.seconds(1) end))
      """
    When I compare the script `./main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  # An init.luau is its folder, as Lute's ModulePath has it: `@self` is the folder and `./` its parent

  @ac-3 @needs-docker
  Scenario: A required folder's init.luau finds ./ beside the folder and @self inside it, as under Lute
    Given a file `main.luau` containing:
      """
      print(require("./lib"))
      """
    And a file `lib/init.luau` containing:
      """
      return require("./x") .. " | " .. require("@self/y")
      """
    And a file `x.luau` containing:
      """
      return "x beside lib"
      """
    And a file `lib/x.luau` containing:
      """
      return "x inside lib"
      """
    And a file `lib/y.luau` containing:
      """
      return "y inside lib"
      """
    And a file `y.luau` containing:
      """
      return "y beside lib"
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  @ac-3 @needs-docker
  Scenario: An init.luau run as the script is its folder, so ./ reaches the folder above it, as under Lute
    Given a file `run/init.luau` containing:
      """
      for _, path in { "./helper", "@self/helper", "./run/helper", "@cfg" } do
      	local ok, result = pcall(require, path)
      	print(path, ok, result)
      end
      """
    And a file `run/helper.luau` containing:
      """
      return "helper beside init.luau"
      """
    And a file `run/.luaurc` containing:
      """
      {"aliases": {"cfg": "./helper"}}
      """
    And a file `helper.luau` containing:
      """
      return "helper in the folder above"
      """
    When I compare the script `run/init.luau` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  # A known difference from Lute (story 030): an init.luau run where neoc runs is that folder, so its ./ is the folder
  # above, which a path does not climb to (story 031); Lute, from the absolute path, reaches it
  @ac-3
  Scenario: An init.luau run where neoc runs finds @self beside it, and its ./ is above the folder neoc runs in
    Given a file `init.luau` containing:
      """
      print(require("@self/helper"))
      print(pcall(require, "./helper"))
      """
    And a file `helper.luau` containing:
      """
      return "helper beside init.luau"
      """
    When I run neoc run --no-prompt init.luau
    Then it exits with status 0
    And stdout is:
      """
      helper beside init.luau
      false	error requiring module "./helper": could not get parent of requiring context
      """

  @ac-3 @needs-docker
  Scenario: An init folder inside a required init folder finds ./ and @self from its own folder, as under Lute
    Given a file `main.luau` containing:
      """
      print(require("./outer"))
      """
    And a file `outer/init.luau` containing:
      """
      return "outer[" .. require("@self/inner") .. "]"
      """
    And a file `outer/inner/init.luau` containing:
      """
      return require("./z") .. " | " .. require("@self/w")
      """
    And a file `outer/z.luau` containing:
      """
      return "z beside inner"
      """
    And a file `outer/inner/z.luau` containing:
      """
      return "z inside inner"
      """
    And a file `outer/inner/w.luau` containing:
      """
      return "w inside inner"
      """
    And a file `outer/w.luau` containing:
      """
      return "w beside inner"
      """
    When I compare the script `main.luau` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  # A known difference from Lute (story 030): neoc does not yet resolve a script path's leading `..` from an absolute
  # working folder, so a require cannot climb above it, and says so in its own words
  @ac-3
  Scenario: A require that climbs above the leading .. of the script's path says neoc does not resolve it yet
    Given a file `project/main.luau` containing:
      """
      print(require("../sibling"))
      require("../../x")
      """
    And a file `sibling.luau` containing:
      """
      return "sibling"
      """
    And a file `cwd/x.luau` containing:
      """
      return "the working folder"
      """
    And I am in the folder `cwd`
    When I run neoc run --no-prompt ../project/main.luau
    Then it exits with status 1
    And stdout is `sibling`
    And stderr says `could not get parent of "..": neoc does not resolve a path above its leading ".." yet`

  @ac-3
  Scenario: An alias whose value climbs above the leading .. of the script's path says so too
    Given a file `.luaurc` containing:
      """
      {"aliases": {"shared": "../shared", "near": "./project/near"}}
      """
    And a file `project/near.luau` containing:
      """
      return "near"
      """
    And a file `project/main.luau` containing:
      """
      print(require("@near"))
      require("@shared")
      """
    And a file `cwd/shared.luau` containing:
      """
      return "the working folder"
      """
    And I am in the folder `cwd`
    When I run neoc run --no-prompt ../project/main.luau
    Then it exits with status 1
    And stdout is `near`
    And stderr says `could not get parent of "..": neoc does not resolve a path above its leading ".." yet`

  # AC 3, module by module: the output Lute v1.0.0 gives for the same script, recorded when the scenario was written

  @ac-3
  Scenario: process.env reads, sets, unsets and lists the environment
    Given the environment variable `NEOC_ALLOW` is `@lute/process`
    And the environment variable `PROBE_GIVEN` is `given`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.env.PROBE_GIVEN, process.env.PROBE_MISSING)
      process.env.PROBE_SET = "set here"
      process.env.PROBE_NUMBER = 42
      process.env.PROBE_GIVEN = nil
      print(process.env.PROBE_SET, process.env.PROBE_NUMBER, typeof(process.env.PROBE_NUMBER), process.env.PROBE_GIVEN)
      local seen = {}
      for name, value in process.env do
      	if string.sub(name, 1, 6) == "PROBE_" then
      		table.insert(seen, name .. "=" .. value)
      	end
      end
      table.sort(seen)
      print(table.concat(seen, ","))
      print(pcall(function()
      	process.env.PROBE_TABLE = {}
      end))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      given	nil
      set here	42	string	nil
      PROBE_NUMBER=42,PROBE_SET=set here
      false	./main.luau:16: invalid argument #3 to '__newindex' (string expected, got table)
      """

  @ac-3 @unix
  Scenario: A process the script starts inherits its environment changes, and run's env overrides them
    Given the environment variable `NEOC_ALLOW` is `@lute/process`
    And the environment variable `PROBE_GIVEN` is `given`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      process.env.PROBE_SET = "set here"
      process.env.PROBE_GIVEN = nil
      print(process.run({ "sh", "-c", "printf 'run sees [%s] [%s]' \"$PROBE_SET\" \"$PROBE_GIVEN\"" }).stdout)
      print(process.system("printf 'system sees [%s]' \"$PROBE_SET\"").stdout)
      print(process.run({ "sh", "-c", "printf '[%s]' \"$PROBE_SET\"" }, { env = { PROBE_SET = "overridden" } }).stdout)
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      run sees [set here] []
      system sees [set here]
      [overridden]
      """

  @ac-3 @unix
  Scenario: process.run gives how a process ended and what it wrote to each stream
    Given the environment variable `NEOC_ALLOW` is `@lute/process`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      local r = process.run({ "sh", "-c", "echo out; echo err 1>&2; exit 4" })
      print(r.ok, r.exitcode, r.signal, r.stdout == "out\n", r.stderr == "err\n")
      r = process.run({ "sh", "-c", "kill -9 $$" })
      print(r.ok, r.exitcode, r.signal)
      r = process.system("exit 7")
      print(r.ok, r.exitcode)
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	4	nil	true	true
      false	0	9
      false	7
      """

  @ac-3 @unix
  Scenario: process.run takes a working folder and a choice of standard streams
    Given the environment variable `NEOC_ALLOW` is `@lute/process`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.run({ "pwd" }, { cwd = "/" }).stdout == "/\n")
      local quiet = process.run({ "sh", "-c", "echo hidden" }, { stdio = "none" })
      print(quiet.ok, "[" .. quiet.stdout .. "]")
      local shared = process.run({ "sh", "-c", "echo straight to the terminal 1>&2" }, { stdio = "inherit" })
      print(shared.ok, "[" .. shared.stdout .. "]")
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      true
      true	[]
      true	[]
      """
    And stderr says `straight to the terminal`

  @ac-3 @unix
  Scenario: process.system runs the command in the shell it is given
    Given the environment variable `NEOC_ALLOW` is `@lute/process`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(process.system("printf '%s runs it' \"$0\"", { system = "/bin/sh" }).stdout)
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is `/bin/sh runs it`

  @ac-3 @unix
  Scenario: process.run and process.system refuse what they cannot start, in Lute's words
    Given the environment variable `NEOC_ALLOW` is `@lute/process`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(pcall(process.run, { "neoc-no-such-program" }))
      print(pcall(process.run, {}))
      print(pcall(process.run, { "true" }, { stdio = "loud" }))
      print(pcall(process.run, { "true" }, { env = 1 }))
      print(pcall(process.system))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Failed to spawn process: no such file or directory
      false	process.run requires a non-empty table of arguments
      false	Invalid stdio kind: loud
      false	process option 'env' must be a table
      false	missing argument #1 to 'system' (string expected)
      """

  @ac-3
  Scenario: process.exit with no status ends the script at once with status 0
    Given the environment variable `NEOC_ALLOW` is `@lute/process`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print("leaving")
      process.exit()
      print("never printed")
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is `leaving`

  @ac-3
  Scenario: process.exit refuses a status that is not a number
    Given the environment variable `NEOC_ALLOW` is `@lute/process`
    And a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(pcall(process.exit, "x"))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	invalid argument #1 to 'exit' (number expected, got string)
      """

  @ac-3
  Scenario: @lute/system describes the machine with values of Lute's shapes
    Given the environment variable `NEOC_ALLOW` is `@lute/system`
    And a file `main.luau` containing:
      """
      local system = require("@lute/system")
      local function shape(name, value)
      	if typeof(value) == "number" then
      		print(name, typeof(value), value > 0)
      	else
      		print(name, typeof(value), #value > 0)
      	end
      end
      shape("os", system.os)
      shape("arch", system.arch)
      shape("hostName", system.hostName())
      shape("tmpdir", system.tmpdir())
      shape("threadCount", system.threadCount())
      shape("totalMemory", system.totalMemory())
      shape("freeMemory", system.freeMemory())
      shape("uptime", system.uptime())
      print(system.freeMemory() <= system.totalMemory(), string.sub(system.tmpdir(), -1) ~= "/")
      print(math.floor(system.threadCount()) == system.threadCount())
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      os	string	true
      arch	string	true
      hostName	string	true
      tmpdir	string	true
      threadCount	number	true
      totalMemory	number	true
      freeMemory	number	true
      uptime	number	true
      true	true
      true
      """

  @ac-3
  Scenario: A file is written, appended to and read back
    Given the environment variable `NEOC_ALLOW` is `@lute/fs`
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local h = fs.open("notes.txt", "w")
      fs.write(h, "first")
      fs.close(h)
      h = fs.open("notes.txt", "a")
      fs.write(h, " then more")
      fs.close(h)
      h = fs.open("notes.txt")
      print(fs.read(h))
      fs.close(h)
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is `first then more`
    And the file `notes.txt` contains `first then more`

  @ac-3
  Scenario: Each open mode opens a file as Lute opens it
    Given the environment variable `NEOC_ALLOW` is `@lute/fs`
    And a file `old.txt` containing:
      """
      old contents
      """
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local function put(path, mode, text)
      	local h = fs.open(path, mode)
      	fs.write(h, text)
      	fs.close(h)
      end
      put("old.txt", "r+", "OLD")
      print(pcall(fs.open, "old.txt", "x"))
      put("new.txt", "x+", "made new")
      put("new.txt", "w+", "replaced")
      put("new.txt", "a+", "!")
      print(pcall(fs.open, "new.txt", "q"))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error opening file old.txt: file already exists
      false	Error decoding mode: q
      """
    And the file `old.txt` holds the line `OLD contents`
    And the file `new.txt` contains `replaced!`

  @ac-3
  Scenario: A handle closed twice, or a file that is not there, is refused in Lute's words
    Given the environment variable `NEOC_ALLOW` is `@lute/fs`
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      print(pcall(fs.open, "missing.txt", "r"))
      local h = fs.open("here.txt", "w")
      fs.close(h)
      print(pcall(fs.close, h))
      print(pcall(fs.write, h, "late"))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error opening file missing.txt: no such file or directory
      false	File handle is already closed
      false	File handle is closed
      """

  @ac-3
  Scenario: stat, exists and type describe what is on disk
    Given the environment variable `NEOC_ALLOW` is `@lute/fs`
    And a file `box/notes.txt` containing:
      """
      nineteen bytes long
      """
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local meta = fs.stat("box/notes.txt")
      print(meta.type, meta.size, meta.permissions.readonly, typeof(meta.modified))
      print(fs.exists("box/notes.txt"), fs.exists("box/nothing"), fs.type("box"), fs.type("box/notes.txt"))
      print(pcall(fs.stat, "box/missing.txt"))
      print(pcall(fs.type, "box/missing.txt"))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      file	20	false	duration
      true	false	dir	file
      false	Error getting metadata of file box/missing.txt: no such file or directory
      false	Error getting type of file box/missing.txt: no such file or directory
      """

  @ac-3
  Scenario: Links, symbolic links and copies are made as Lute makes them
    Given the environment variable `NEOC_ALLOW` is `@lute/fs`
    And a file `notes.txt` containing:
      """
      shared text
      """
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.link("notes.txt", "hard.txt")
      fs.symlink("notes.txt", "soft.txt")
      fs.copy("notes.txt", "copy.txt")
      print(fs.type("soft.txt"), fs.type("hard.txt"), fs.type("copy.txt"))
      print(pcall(fs.link, "notes.txt", "copy.txt"))
      print(pcall(fs.copy, "missing.txt", "x.txt"))
      fs.remove("notes.txt")
      print(fs.exists("notes.txt"), fs.exists("hard.txt"), fs.exists("soft.txt"))
      print(pcall(fs.remove, "notes.txt"))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      file	file	file
      false	link: Error creating link from notes.txt to copy.txt: file already exists
      false	copy: Error copying file from missing.txt to x.txt: no such file or directory
      false	true	false
      false	Error removing file notes.txt: no such file or directory
      """
    And the file `hard.txt` holds the line `shared text`
    And the file `copy.txt` holds the line `shared text`
    And the file `notes.txt` does not exist

  @ac-3
  Scenario: Folders are made, listed and removed, and refused in Lute's words
    Given the environment variable `NEOC_ALLOW` is `@lute/fs`
    And a file `box/a.txt` containing:
      """
      a
      """
    And a file `box/inner/b.txt` containing:
      """
      b
      """
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.mkdir("box/sub")
      local entries = {}
      for _, entry in fs.listdir("box") do
      	table.insert(entries, entry.name .. ":" .. entry.type)
      end
      table.sort(entries)
      print(table.concat(entries, " "))
      print(pcall(fs.mkdir, "box/sub"))
      print(pcall(fs.rmdir, "box"))
      print(pcall(fs.listdir, "nowhere"))
      fs.rmdir("box/sub")
      print(fs.exists("box/sub"))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      a.txt:file inner:dir sub:dir
      false	Error creating directory box/sub: file already exists
      false	Error removing directory box: directory not empty
      false	listdir: Error listing directory nowhere (no such file or directory)
      false
      """
    And the file `box/sub` does not exist

  @ac-3
  Scenario: io.write writes strings and numbers as they are, and refuses a table
    Given the environment variable `NEOC_ALLOW` is `@lute/io`
    And a file `main.luau` containing:
      """
      local io = require("@lute/io")
      io.write("text ", 42, " ", 1.5, "\n")
      io.write()
      print(pcall(io.write, "a", {}))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      text 42 1.5
      false	invalid argument #2 to 'write' (string expected, got table)
      """

  @ac-3
  Scenario: io.read gives what is piped in, then says the input has ended
    Given the environment variable `NEOC_ALLOW` is `@lute/io`
    And standard input holds:
      """
      piped line one
      line two
      """
    And a file `main.luau` containing:
      """
      local io = require("@lute/io")
      local chunks = {}
      while true do
      	local ok, data = pcall(io.read)
      	if not ok then
      		print("then:", data)
      		break
      	end
      	table.insert(chunks, data)
      end
      print(#table.concat(chunks), table.concat(chunks))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      then:	end of file
      24	piped line one
      line two
      """

  @ac-3
  Scenario: A digest is taken of a buffer as of a string
    Given the environment variable `NEOC_ALLOW` is `@lute/crypto`
    And a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local function hex(b)
      	local out = {}
      	for i = 0, buffer.len(b) - 1 do
      		table.insert(out, string.format("%02x", buffer.readu8(b, i)))
      	end
      	return table.concat(out)
      end
      print(hex(crypto.digest(crypto.hash.sha256, buffer.fromstring("abc"))))
      print(hex(crypto.digest(crypto.hash.sha256, buffer.create(0))))
      print(pcall(crypto.digest, {}, "abc"))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
      e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
      false	invalid argument #1 to 'digest' (hash function expected, got table)
      """

  @ac-3
  Scenario: A sealed box opens with its key, from a string or a buffer
    Given the environment variable `NEOC_ALLOW` is `@lute/crypto`
    And a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local key = crypto.secretbox.keygen()
      local box = crypto.secretbox.seal("secret message", key)
      print(buffer.len(key), buffer.len(box.nonce), buffer.len(box.ciphertext), buffer.len(box.key))
      print(buffer.tostring(crypto.secretbox.open(box)))
      print(buffer.tostring(crypto.secretbox.open(crypto.secretbox.seal(buffer.fromstring("bytes")))))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      32	24	30	32
      secret message
      bytes
      """

  @ac-3
  Scenario: A tampered box, a short key or nonce, and a box that is not a table are refused in Lute's words
    Given the environment variable `NEOC_ALLOW` is `@lute/crypto`
    And a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local key = crypto.secretbox.keygen()
      local box = crypto.secretbox.seal("secret message", key)
      buffer.writeu8(box.ciphertext, 0, bit32.bxor(buffer.readu8(box.ciphertext, 0), 1))
      print(pcall(crypto.secretbox.open, box))
      print(pcall(crypto.secretbox.seal, "m", buffer.create(31)))
      print(pcall(crypto.secretbox.open, { nonce = buffer.create(23), ciphertext = box.ciphertext, key = key }))
      print(pcall(crypto.secretbox.open, 1))
      print(pcall(crypto.secretbox.open, true))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	open: failed to verify the message
      false	open: key buffer should be 32 bytes
      false	open: nonce buffer should be 24 bytes
      false	attempt to index number with 'ciphertext'
      false	attempt to index boolean with 'ciphertext'
      """

  @ac-3 @slow
  Scenario: A password hash verifies the password it was made from and no other
    Given the environment variable `NEOC_ALLOW` is `@lute/crypto`
    And a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local hash = crypto.password.hash("correct horse")
      print(buffer.len(hash), string.sub(buffer.tostring(hash), 1, 10))
      print(crypto.password.verify(hash, "correct horse"), crypto.password.verify(hash, "wrong"))
      print(pcall(crypto.password.verify, hash))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      128	$argon2id$
      true	false
      false	hash: expected 2 arguments, but got 1
      """

  @ac-3
  Scenario: Durations are made from each unit and read back in each unit
    Given the environment variable `NEOC_ALLOW` is `@lute/time`
    And a file `main.luau` containing:
      """
      local duration = require("@lute/time").duration
      local d = duration.create(90061, 123456789)
      print(d:toSeconds(), d:toMinutes(), d:toHours(), d:toDays(), d:toWeeks())
      print(d:toMilliseconds(), d:toMicroseconds(), d:toNanoseconds())
      print(d:subsecnanos(), d:subsecmicros(), d:subsecmillis())
      print(duration.nanoseconds(1500):toNanoseconds(), duration.microseconds(1500):toMicroseconds())
      print(duration.milliseconds(1500):toSeconds(), duration.minutes(3):toSeconds(), duration.hours(2):toMinutes())
      print(duration.days(14):toWeeks(), duration.weeks(1):toDays(), duration.days(10):toWeeks())
      print(tostring(duration.seconds(5)), tostring(duration.milliseconds(1500)))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      90061.123456789	1501.0187242798168	25.016978737996947	1	0
      90061123	90061123456	90061123456789
      123456789	123456	123
      1500	1500
      1.5	180	120
      2	7	1
      5.000000000	1.500000000
      """

  @ac-3
  Scenario: Duration arithmetic clamps at zero, and instants measure elapsed time
    Given the environment variable `NEOC_ALLOW` is `@lute/time`
    And a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      print((duration.seconds(5) + duration.milliseconds(250)):toSeconds())
      print((duration.seconds(5) - duration.seconds(8)):toSeconds(), (duration.seconds(5) - duration.milliseconds(250)):toSeconds())
      print((duration.seconds(5) * 3):toSeconds(), (duration.seconds(6) / 4):toSeconds())
      print(duration.seconds(1) == duration.milliseconds(1000), duration.seconds(1) < duration.seconds(2), duration.seconds(3) <= duration.seconds(2))
      local start = time.now()
      print(typeof(start), typeof(start:elapsed()), start:elapsed() >= 0, time.since(start) >= 0, time.now() - start >= duration.seconds(0))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      5.25
      0	4.75
      15	1.5
      true	true	false
      instant	number	true	true	true
      """

  @ac-3
  Scenario: A bad duration is refused in Lute's words
    Given the environment variable `NEOC_ALLOW` is `@lute/time`
    And a file `main.luau` containing:
      """
      local time = require("@lute/time")
      print(pcall(time.duration.seconds, -1))
      print(pcall(time.duration.seconds, "five"))
      print(pcall(time.duration.weeks, 1e300))
      print(pcall(function()
      	return time.duration.seconds(1) + 1
      end))
      print(pcall(time.since, 5))
      """
    When I run neoc run --no-prompt ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	duration cannot be negative
      false	invalid argument #1 to 'seconds' (number expected, got string)
      false	duration is too large
      false	./main.luau:6: invalid argument #2 to 'Duration__add' (duration expected, got number)
      false	invalid argument #1 to 'since' (instant expected, got number)
      """

  @ac-3 @needs-docker
  Scenario: A script's error that quotes a failed require prints the same under neoc as under Lute
    Given a file `wrap.luau` containing:
      """
      local ok, err = pcall(require, "./nothing")
      error("Cannot load the configured JSON backend: " .. err)
      """
    When I compare the script `wrap.luau` under neoc and under Lute with arguments ``
    Then both exit with status 1
    And both print the same stderr
