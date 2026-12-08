--!nocheck
-- Story 016: Run a compiled executable under zero trust.

local proc = require("../harness/proc")
local runner = require("../harness/runner")

local STORY = { "neoc", "016" }
local flat, PROMPT_END = runner.flat, runner.PROMPT_END

local PROBE = 'local out = {}\nfor _, m in ipairs({"@neoc/json", "@neoc/fs", "@neoc/text"}) do\n'
	.. '  out[#out + 1] = tostring((pcall(require, m)))\nend\nprint(table.concat(out, " "))'

local BUILD_BUNDLE = 'local c = require("@neoc/compile")\nassert(c.bundle({ entrypoint = "main.luau", output = "built" }))'

local function allowJson(list: { string }): string
	local items = {}
	for _, m in list do
		table.insert(items, `"{m}"`)
	end
	return `\{ "allow": [{table.concat(items, ", ")}] }`
end

local function compileApp(spec: any, sandbox: any, name: string?, main: string?, allow: { string }?): string
	local n = name or "app"
	sandbox:write(`{n}/main.luau`, main or PROBE)
	if allow ~= nil then
		sandbox:write(`{n}/neoc.json`, allowJson(allow))
	end
	local res = sandbox:neoc({ "compile", n })
	spec.eq(res.code, 0, res)
	return `{sandbox.work}/{n}/{n}`
end

--- Build an executable from main.luau with a script that uses @neoc/compile (what a platform script does).
local function libCompile(spec: any, sandbox: any, allowFlags: string): string
	sandbox:write("main.luau", PROBE)
	sandbox:write("build.luau", BUILD_BUNDLE)
	local allow = if allowFlags ~= "" then "@neoc/compile," .. allowFlags else "@neoc/compile"
	local res = sandbox:run({ "--allow", allow, "build.luau" })
	spec.eq(res.code, 0, res)
	return sandbox.work .. "/built"
end

local function runExe(sandbox: any, exe: string, args: { string }?, kw: any?): any
	local o = table.clone(kw or {})
	o.exe = exe
	o.cwd = o.cwd or sandbox.root
	return sandbox:neoc(args or {}, o)
end

return function(spec)
	spec.test("neoc compile carries the modules in neoc json", { story = STORY, ac = 1 }, function(t)
		-- The executable carries the modules in `neoc.json`...
		local sandbox = t.sandbox()
		local exe = compileApp(spec, sandbox, nil, nil, { "@neoc/json" })
		spec.eq(spec.words(runExe(sandbox, exe).stdout), { "true", "false", "false" })
	end)

	spec.test("a lib compile build carries the allow flags", { story = STORY, ac = 1 }, function(t)
		-- ...the `--allow` flags... present at build time.
		local sandbox = t.sandbox()
		local exe = libCompile(spec, sandbox, "@neoc/json,@neoc/text")
		spec.eq(spec.words(runExe(sandbox, exe).stdout), { "true", "false", "true" })
	end)

	spec.test("a lib compile build carries the allow always answers", { story = STORY, ac = 1 }, function(t)
		-- ...and the allow always answers present at build time.
		local sandbox = t.sandbox()
		sandbox:write("main.luau", PROBE)
		sandbox:write("build.luau", 'require("@neoc/json")\n' .. BUILD_BUNDLE)
		local r = sandbox:tty({ "run", "--allow", "@neoc/compile", "build.luau" }, { typed = { "a" } }) -- @neoc/json: allow always
		spec.eq(r.status, 0, r)
		spec.eq(spec.words(runExe(sandbox, sandbox.work .. "/built").stdout), { "true", "false", "false" })
	end)

	spec.test("the executable never carries an allow once answer", { story = STORY, ac = 2 }, function(t)
		-- The executable never carries an allow once answer.
		local sandbox = t.sandbox()
		sandbox:write("main.luau", PROBE)
		sandbox:write("build.luau", 'require("@neoc/json")\n' .. BUILD_BUNDLE)
		local r = sandbox:tty({ "run", "--allow", "@neoc/compile", "build.luau" }, { typed = { "o" } }) -- @neoc/json: allow once
		spec.eq(r.status, 0, r)
		spec.eq(spec.words(runExe(sandbox, sandbox.work .. "/built").stdout), { "false", "false", "false" })
	end)

	spec.test("the executable never prompts even at a terminal", { story = STORY, ac = 3 }, function(t)
		-- The executable never prompts, even at a terminal.
		local sandbox = t.sandbox()
		local exe = compileApp(spec, sandbox, nil, 'require("@neoc/fs")\nprint("RA" .. "N")', {})
		local r = sandbox:tty({}, { exe = exe }) -- a prompt would stall here
		spec.ok(not spec.contains(r.text, PROMPT_END) and not spec.contains(r.text, "RAN") and r.status == 1 and spec.contains(flat(r.text), "permission denied"), r)
	end)

	spec.test("a module outside the carried set is refused saying it was built without it", { story = STORY, ac = 4 }, function(t)
		-- A module outside the carried set is refused with an error that says the executable was built without it, and that the fix is to rebuild with the module allowed.
		local sandbox = t.sandbox()
		local exe = compileApp(spec, sandbox, nil, 'require("@neoc/fs")', { "@neoc/json" })
		local res = runExe(sandbox, exe)
		spec.eq(res.code, 1, res)
		local err = res.flat_stderr
		spec.ok(spec.contains(err, 'permission denied for module "@neoc/fs"') and spec.contains(err, "this executable was built without it"))
		spec.has(err, 'Rebuild it with "@neoc/fs" allowed (neoc.json, --allow @neoc/fs or -A)')
	end)

	spec.test("the refusal shows the call site", { story = STORY, ac = 5 }, function(t)
		-- The refusal shows the call site.
		local sandbox = t.sandbox()
		local exe = compileApp(spec, sandbox, nil, 'local x = 1\nlocal fs = require("@neoc/fs")', {})
		local res = runExe(sandbox, exe)
		spec.eq(res.code, 1, res)
		-- the require is on line 2 of the app's main.luau; "<file>:<line>" must point at it, not at somewhere inside neoc
		spec.ok(spec.contains(res.flat_stderr, "main.luau:2") or spec.contains(res.flat_stderr, "<chunk>:2"), res.stderr)
	end)

	spec.test("flags and a neoc json beside it cannot widen an executable", { story = STORY, ac = 6 }, function(t)
		-- An executable cannot be given more modules at run time by flags or a `neoc.json` beside it: its arguments are the script's, and neoc's own command line is not parsed.
		local sandbox = t.sandbox()
		local exe = compileApp(spec, sandbox, nil, 'print(table.concat(_NEOC_ARGS or {}, " "))\nlocal ok = pcall(require, "@neoc/fs")\nprint(ok)', {})
		local beside = sandbox.root .. "/beside"
		proc.mkdirp(beside)
		proc.write(beside .. "/neoc.json", '{ "allow": ["@neoc/fs"] }')
		for _, args in { { "--allow", "@neoc/fs" }, { "-A" }, { "--allow=@neoc/fs", "--no-prompt" } } do
			local res = runExe(sandbox, exe, args, { cwd = beside })
			spec.ok(res.code == 0, res)
			spec.eq(spec.lines(res.stdout), { table.concat(args, " "), "false" }, res)
		end
	end)
end
