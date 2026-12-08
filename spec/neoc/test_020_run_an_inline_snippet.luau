--!nocheck
-- Story 020: Run an inline snippet.

local runner = require("../harness/runner")

local STORY = { "neoc", "020" }
local flat = runner.flat

return function(spec)
	local trim = spec.trim

	-- `neoc run -e 'print(1 + 2)'` (or `--eval`) runs the snippet and prints `3`.
	for _, flag in { "-e", "--eval" } do
		spec.test(`eval runs the snippet and prints [{flag}]`, { story = STORY, ac = 1 }, function(t)
			local sandbox = t.sandbox()
			local res = sandbox:neoc({ "run", flag, "print(1 + 2)" })
			spec.ok(res.code == 0 and trim(res.stdout) == "3", res)
		end)
	end

	-- There is one source of program text: `-e <source>` stands where a script would, so every argument after the source is
	-- the snippet's, a script path included, and an `-e` after a script is the script's argument (decision 037).
	spec.test("eval stands where a script would", { story = STORY, ac = 2 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("a.luau", 'print("script", table.concat(_NEOC_ARGS, "|"))')
		local res = sandbox:eval('print(table.concat(_NEOC_ARGS, "|"))', { "a.luau" })
		spec.ok(res.code == 0 and trim(res.stdout) == "a.luau", res) -- the path is the snippet's, not run
		res = sandbox:run({ "a.luau", "-e", "print(1)" })
		spec.ok(res.code == 0 and trim(res.stdout) == "script\t-e|print(1)", res) -- the -e is the script's
	end)

	-- A fault in the snippet names the chunk `<eval>`.
	spec.test("a fault in the snippet names the chunk eval", { story = STORY, ac = 3 }, function(t)
		local sandbox = t.sandbox()
		local res = sandbox:eval('local x = 1\nerror("boom")')
		spec.ok(
			res.code == 1 and spec.contains(res.stderr, "<eval>") and spec.contains(res.stderr, ":2:") and spec.contains(res.stderr, "boom"),
			res
		)
		local syntax = sandbox:eval("local x = = 1")
		spec.ok(syntax.code == 1 and spec.contains(syntax.stderr, "<eval>"), syntax)
	end)

	-- Permissions work as for a script: an unallowed module is asked about or refused, with the call site `<eval>:<line>`
	-- and the source line.
	spec.test("permissions work as for a script with call site eval line", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		local res = sandbox:eval('local a = 1\nlocal fs = require("@neoc/fs")')
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, "<eval>:2"), res)
		spec.has(res.stderr, 'local fs = require("@neoc/fs")') -- the source line
		local asked = sandbox:tty({ "run", "-e", 'local a = 1\nlocal fs = require("@neoc/fs")' }, { typed = { "n" } })
		local prompt = asked.prompt
		spec.ok(spec.contains(flat(prompt), "<eval>:2") and spec.contains(prompt, 'local fs = require("@neoc/fs")'), asked)
		local ok = sandbox:run({ "--allow", "@neoc/fs", "-e", 'require("@neoc/fs") print("ok")' })
		spec.eq(trim(ok.stdout), "ok", ok)
	end)

	-- The arguments after the source are the snippet's, as for a script: `neoc run -e 'print(...)' a b`.
	spec.test("arguments after the source reach the snippet", { story = STORY, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		local res = sandbox:eval('print(table.concat(_NEOC_ARGS, "|"))', { "x", "y" })
		spec.ok(res.code == 0 and trim(res.stdout) == "x|y", res)
		res = sandbox:eval('print(table.concat(_NEOC_ARGS, "|"))', { "--", "x", "--allow" })
		spec.ok(res.code == 0 and trim(res.stdout) == "--|x|--allow", res)
		spec.eq(trim(sandbox:eval("print(_NEOC_ARGS)").stdout), "nil")
	end)

	-- `require` finds Luau files from the working directory.
	spec.test("require finds luau files from the working directory", { story = STORY, ac = 6 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("greet.luau", 'return "hello from a file"')
		sandbox:write("sub/inner.luau", 'return "inner"')
		spec.eq(trim(sandbox:eval('print(require("greet"), require("sub.inner"))').stdout), "hello from a file\tinner")
	end)
end
