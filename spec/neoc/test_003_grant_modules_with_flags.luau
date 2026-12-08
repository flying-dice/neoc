--!nocheck
-- Story 003: Grant modules with flags.

local runner = require("../harness/runner")

local STORY = { "neoc", "003" }
local flat, PROMPT_END = runner.flat, runner.PROMPT_END

local TWO = 'local ok1 = pcall(require, "@neoc/http")\nlocal ok2 = pcall(require, "@neoc/json")\n'
	.. 'local ok3 = pcall(require, "@neoc/fs")\nprint(ok1, ok2, ok3)'

local function concat(a: { string }, b: { string }): { string }
	local out = {}
	for _, x in a do
		table.insert(out, x)
	end
	for _, x in b do
		table.insert(out, x)
	end
	return out
end

return function(spec)
	spec.test("allow allows that module for this run and nothing else", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		local res = sandbox:script(TWO, { "--allow", "@neoc/http" })
		spec.eq(spec.words(res.stdout), { "true", "false", "false" }, res)
		spec.ok(not sandbox:exists("neoc.json"))
		spec.eq(spec.words(sandbox:run({ "main.luau" }).stdout), { "false", "false", "false" }) -- for this run only
	end)

	spec.test("allow can be repeated or comma separated", { story = STORY, ac = 2 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("main.luau", TWO)
		local repeated = sandbox:run({ "--allow", "@neoc/http", "--allow", "@neoc/fs", "main.luau" })
		local comma = sandbox:run({ "--allow", "@neoc/http,@neoc/fs", "main.luau" })
		spec.eq(spec.words(repeated.stdout), { "true", "false", "true" }, repeated)
		spec.eq(spec.words(comma.stdout), { "true", "false", "true" }, comma)
	end)

	spec.test("allow adds to neoc json and flag order does not matter", { story = STORY, ac = 3 }, function(t)
		local sandbox = t.sandbox()
		-- neoc's flags come before the script: every argument after the script is the script's (decision 037).
		sandbox:write("neoc.json", '{ "allow": ["@neoc/json"] }')
		sandbox:write("main.luau", TWO)
		local a = sandbox:run({ "--allow", "@neoc/http", "--no-prompt", "--allow", "@neoc/fs", "main.luau" })
		local b = sandbox:run({ "--no-prompt", "--allow", "@neoc/fs", "--allow", "@neoc/http", "main.luau" })
		spec.eq(spec.words(a.stdout), { "true", "true", "true" }, a)
		spec.eq(spec.words(b.stdout), { "true", "true", "true" }, b)
	end)

	spec.test(
		"an allow after the script is the scripts argument and grants nothing",
		{ story = STORY, ac = 3, also = { { "neoc", "021", 5 } } },
		function(t)
			local sandbox = t.sandbox()
			local res = sandbox:script('print(table.concat(_NEOC_ARGS, "|"))\nprint((pcall(require, "@neoc/fs")))', { "--no-prompt" }, { args = { "--allow", "@neoc/fs" } })
			spec.eq(res.code, 0, res)
			spec.eq(spec.lines(res.stdout), { "--allow|@neoc/fs", "false" }, res)
		end
	)

	spec.test("allow all allows every module without asking", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("main.luau", TWO)
		for _, flag in { "-A", "--allow-all" } do
			local res = sandbox:run({ flag, "main.luau" })
			spec.eq(spec.words(res.stdout), { "true", "true", "true" }, res)
		end
		local r = sandbox:tty({ "run", "-A", "main.luau" })
		spec.ok(not spec.contains(r.text, PROMPT_END) and r.status == 0, r)
	end)

	spec.test("no prompt refuses even at a terminal", { story = STORY, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("main.luau", 'require("@neoc/fs")\nprint("RA" .. "N")')
		local r = sandbox:tty({ "run", "--no-prompt", "main.luau" }) -- would stall on a prompt
		spec.ok(not spec.contains(r.text, PROMPT_END) and not spec.contains(r.text, "RAN") and r.status == 1, r)
		spec.has(flat(r.text), "permission denied", r)
	end)

	for _, flags in { { "-A", "--no-prompt" }, { "--no-prompt", "-A" } } do
		spec.test(`allow all wins over no prompt [{table.concat(flags, " ")}]`, { story = STORY, ac = 6 }, function(t)
			local res = t.sandbox():script(TWO, flags)
			spec.eq(spec.words(res.stdout), { "true", "true", "true" }, res)
		end)
	end

	spec.test("an unknown namespaced name in a flag is an error and the script does not start", { story = STORY, ac = 7 }, function(t)
		local res = t.sandbox():script('print("started")', { "--allow", "@neoc/jsn" })
		spec.ok(res.code == 1 and not spec.contains(res.stdout, "started"), res)
		spec.ok(spec.contains(res.stderr, "--allow") and spec.contains(res.stderr, "@neoc/jsn"), res)
		spec.has(res.flat_stderr, 'did you mean "@neoc/json"')
	end)

	spec.test("allow by bare name allows a native library", { story = STORY, ac = 8, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		sandbox:putNative(libs:good())
		sandbox:write("main.luau", 'local m = require("./hello_native")\nprint(m.add(2, 3))')
		local denied = sandbox:run({ "main.luau" })
		spec.ok(denied.code == 1 and spec.contains(denied.output, "permission denied"), denied)
		local allowed = sandbox:run({ "--allow", "hello_native", "main.luau" })
		spec.ok(allowed.code == 0 and spec.trim(allowed.stdout) == "5", allowed)
	end)

	for _, command in { { "compile" }, { "bundle", "main.luau", "-o", "out.luau" } } do
		for _, flag in { { "--allow", "@neoc/json" }, { "-A" }, { "--no-prompt" } } do
			spec.test(`compile and bundle take none of these flags [{command[1]} {table.concat(flag, " ")}]`, { story = STORY, ac = 9 }, function(t)
				local sandbox = t.sandbox()
				sandbox:write("main.luau", 'print("x")')
				local res = sandbox:neoc(concat(command, flag))
				spec.ok(res.code == 2 and spec.contains(res.stderr, "unexpected argument"), res)
			end)
		end
	end
end
