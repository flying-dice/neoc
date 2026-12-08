--!nocheck
-- Story 004: Be refused clearly when there is nobody to ask.

local proc = require("../harness/proc")
local runner = require("../harness/runner")
local target = require("../harness/target")

local STORY = { "neoc", "004" }
local flat, PROMPT_END = runner.flat, runner.PROMPT_END

local SCRIPT = 'print("before")\nlocal fs = require("@neoc/fs")\nprint("RA" .. "N")'

return function(spec)
	spec.test("with no terminal an unallowed module does not wait for input", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		-- When stdin or stderr is not a terminal (CI, a pipe, a redirect) and an unallowed module is required, the run does not wait for input.
		sandbox:write("main.luau", SCRIPT)
		-- stdin is a pipe that holds content: a prompt would read it, and "o" would allow the module
		local piped = sandbox:run({ "main.luau" }, { stdin = "o\n", timeout = 30 })
		spec.ok(piped.code == 1 and not spec.contains(piped.stdout, "RAN") and not spec.contains(piped.output, PROMPT_END), piped)
		if target.isDocker() then
			t:skip("docker target: the piped half passed; `docker run -t` makes stdin, stdout and stderr one terminal, so 'stdin a terminal, stderr a file' cannot be set up (the local target runs it)")
		end
		-- stdin is a terminal but stderr is redirected to a file
		local r = sandbox:tty({ "-c", 'exec "$0" run main.luau 2> err.txt', sandbox.neoc_bin }, { exe = "/bin/sh" }) -- would stall at a prompt
		spec.ok(r.status == 1 and not spec.contains(r.text, PROMPT_END) and not spec.contains(r.text, "RAN"), r)
		spec.has(sandbox:read("err.txt"), "permission denied")
	end)

	spec.test("the same refusal happens with no prompt at a terminal", { story = STORY, ac = 2 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("main.luau", SCRIPT)
		local r = sandbox:tty({ "run", "--no-prompt", "main.luau" })
		spec.ok(r.status == 1 and not spec.contains(r.text, PROMPT_END) and spec.contains(flat(r.text), "permission denied"), r)
	end)

	spec.test("the error names the module the call site and the three fixes", { story = STORY, ac = 3 }, function(t)
		local sandbox = t.sandbox()
		local res = sandbox:script(SCRIPT)
		local err = res.flat_stderr
		spec.has(err, 'permission denied for module "@neoc/fs"')
		spec.has(err, "main.luau:2:12") -- file, line and column of the require
		spec.has(res.stderr, 'local fs = require("@neoc/fs")') -- the source line
		spec.has(err, 'Add "@neoc/fs" to "allow" in neoc.json, run with --allow @neoc/fs, or run with -A')
		spec.has(err, "neoc::E0004")
	end)

	spec.test("the framed snippet shows the file that made the require", { story = STORY, ac = 3 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("other.luau", 'local fs = require("@neoc/fs") -- text-from-other-file\nreturn fs')
		sandbox:write("main.luau", 'local x = 1 -- text-from-main-file\nlocal o = require("other")')
		local res = sandbox:run({ "main.luau" })
		spec.ok(res.code == 1 and spec.contains(res.stderr, "other.luau:1"), res)
		spec.ok(spec.contains(res.stderr, "text-from-other-file") and not spec.contains(res.stderr, "text-from-main-file"), res)
	end)

	spec.test("the process exits with status 1", { story = STORY, ac = 4 }, function(t)
		spec.eq(t.sandbox():script(SCRIPT).code, 1)
	end)

	spec.test("a script that catches the error with pcall reads the same message", { story = STORY, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		local res = sandbox:script('local ok, err = pcall(require, "@neoc/fs")\nprint(ok)\nprint(tostring(err))')
		spec.eq(res.code, 0, res)
		spec.startsWith(res.stdout, "false\n")
		local caught = flat(res.stdout)
		spec.has(caught, 'permission denied for module "@neoc/fs"')
		spec.has(caught, 'Add "@neoc/fs" to "allow" in neoc.json, run with --allow @neoc/fs, or run with -A')
	end)

	spec.test("a refusal writes nothing to disk", { story = STORY, ac = 6 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("main.luau", SCRIPT)
		local beforeWork, beforeHome = proc.tree(sandbox.work), proc.tree(sandbox.home)
		local res = sandbox:run({ "main.luau" })
		spec.eq(res.code, 1, res)
		spec.eq(proc.tree(sandbox.work), beforeWork)
		spec.eq(proc.tree(sandbox.home), beforeHome)
	end)
end
