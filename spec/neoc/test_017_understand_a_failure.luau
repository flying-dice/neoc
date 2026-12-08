--!nocheck
-- Story 017: Understand a failure from its message.

local proc = require("../harness/proc")
local runner = require("../harness/runner")

local STORY = { "neoc", "017" }
local flat = runner.flat

local function nonblank(spec: any, text: string): { string }
	local out = {}
	for _, l in spec.lines(text) do
		if spec.trim(l) ~= "" then
			table.insert(out, l)
		end
	end
	return out
end

return function(spec)
	spec.test("a denied module shows the module the call site and the three fixes", { story = STORY, ac = 1 }, function(t)
		-- A denied module shows the module, the call site and the three fixes.
		local sandbox = t.sandbox()
		local res = sandbox:script('local fs = require("@neoc/fs")')
		local err = res.flat_stderr
		spec.ok(spec.contains(err, 'permission denied for module "@neoc/fs"') and spec.contains(err, "main.luau:1:12"), res)
		spec.has(err, 'Add "@neoc/fs" to "allow" in neoc.json, run with --allow @neoc/fs, or run with -A')
	end)

	spec.test("a module that cannot be found lists everything tried in loader order", { story = STORY, ac = 2 }, function(t)
		-- A module that cannot be found lists everything tried, in `package.loaders` order...
		local sandbox = t.sandbox()
		local res = sandbox:script('require("nothing_by_that_name")')
		local err = res.stderr
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, "module 'nothing_by_that_name' not found"), res)
		local order = {}
		for _, tail in {
			"nothing_by_that_name.luau'", "nothing_by_that_name.lua'", "nothing_by_that_name/init.luau'",
			"nothing_by_that_name/init.lua'", "if 'nothing_by_that_name' is a native library",
		} do
			local i = string.find(err, tail, 1, true)
			spec.ok(i ~= nil, err)
			table.insert(order, i)
		end
		for i = 2, #order do
			spec.ok(order[i - 1] <= order[i], err)
		end
		-- no library is looked for by a bare name (decision 033): the last line says how to reach one
		spec.ok(not spec.contains(err, "nothing_by_that_name.so'"), err)
		spec.has(err, "neoc::E0001")
	end)

	spec.test("a name that looks like a builtin gets the closest names", { story = STORY, ac = 2 }, function(t)
		-- ...and the closest built-in names when the name looks like one.
		local sandbox = t.sandbox()
		local res = sandbox:script('require("@neoc/jsn")')
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, 'did you mean "@neoc/json"'), res)
		spec.ok(spec.contains(res.stderr, "neoc::E0001") and spec.contains(res.flat_stderr, "module '@neoc/jsn' not found"), res)
		res = sandbox:script('require("@neoc/fz")')
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, 'did you mean "@neoc/fs"'), res)
	end)

	spec.test("an abi mismatch names both strings and what to rebuild", { story = STORY, ac = 3, tags = { "native" } }, function(t)
		-- An ABI mismatch names both strings and says what to rebuild.
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local abi = t.neoc_abi()
		sandbox:putNative(libs:stale())
		local res = sandbox:script('print(select(2, pcall(require, "./hello_native")))', { "--allow", "hello_native" })
		local out = flat(res.stdout)
		spec.ok(spec.contains(out, "neoc-module/1 luau/1 mlua/0.0.0") and spec.contains(out, abi) and spec.contains(out, "Rebuild it against the neoc-module crate"), res)
	end)

	spec.test("a library not built yet names the file and says to run cargo build release at compile", { story = STORY, ac = 4, tags = { "native" } }, function(t)
		-- A native library that is not built yet names the file it looked for and says to run `cargo build --release`.
		local sandbox = t.sandbox()
		sandbox:write("app/main.luau", 'require("./hello_native")')
		sandbox:write("app/neoc.json", '{ "allow": ["hello_native"] }')
		local res = sandbox:neoc({ "compile", "app" })
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, "hello_native.so") and spec.contains(res.flat_stderr, "cargo build --release"), res)
	end)

	spec.test("a library not built yet says to run cargo build release at run time too", { story = STORY, ac = 4, tags = { "native" } }, function(t)
		-- ...(at run time as well as when compiling).
		local sandbox = t.sandbox()
		local res = sandbox:script('require("hello_native")', { "--allow", "hello_native" })
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, "cargo build --release"), res)
	end)

	for _, c in {
		{ "{ nope", "not valid JSON", "not-valid-json" },
		{ '{ "allow": "@neoc/json" }', '"allow" must be an array', "allow-not-an-array" },
	} do
		spec.test(`an invalid neoc json names the file what is wrong and the expected shape [{c[3]}]`, { story = STORY, ac = 5 }, function(t)
			-- A `neoc.json` that is invalid names the file and what is wrong, and shows what the file should look like.
			local sandbox = t.sandbox()
			sandbox:write("neoc.json", c[1])
			local res = sandbox:script("print(1)")
			local err = res.flat_stderr
			spec.ok(res.code == 1 and spec.contains(err, "neoc.json") and spec.contains(err, c[2]), res)
			spec.has(err, 'neoc.json is { "allow": ["@neoc/http", "@neoc/fs"] }')
		end)
	end

	spec.test("an unknown module in a flag or neoc json names where it was written", { story = STORY, ac = 6 }, function(t)
		-- An unknown module in a flag or `neoc.json` names where it was written and lists the closest names.
		local sandbox = t.sandbox()
		local flag = sandbox:script("print(1)", { "--allow", "@neoc/fz" })
		spec.ok(spec.contains(flag.flat_stderr, "in --allow") and spec.contains(flag.flat_stderr, 'did you mean "@neoc/fs"'), flag)
		sandbox:write("neoc.json", '{ "allow": ["@neoc/fz"] }')
		local cfg = sandbox:run({ "main.luau" })
		spec.ok(spec.contains(cfg.flat_stderr, "neoc.json") and spec.contains(cfg.flat_stderr, 'did you mean "@neoc/fs"'), cfg)
		spec.ok(spec.contains(flag.stderr, "neoc::E0005") and spec.contains(cfg.stderr, "neoc::E0005"))
	end)

	spec.test("an archive over a limit names the limit", { story = STORY, ac = 7 }, function(t)
		-- An archive over a limit names the limit.
		local sandbox = t.sandbox()
		local files = { ["main.luau"] = "print(1)" }
		for i = 0, 2000 do
			files[`f{i}.txt`] = "x"
		end
		local target = sandbox:makeZip("many.zip", files)
		local res = sandbox:run({ target })
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, "more than 2000 entries"), res)
		res = sandbox:run({ sandbox:makeZip("long.zip", { ["main.luau"] = "print(1)", [string.rep("a", 241) .. ".luau"] = "x" }) })
		spec.has(res.flat_stderr, "path over 240 characters", res)
	end)

	spec.test("a runtime error in a script shows the file and line", { story = STORY, ac = 8 }, function(t)
		-- A runtime error in a script shows the file and line.
		local sandbox = t.sandbox()
		local res = sandbox:script('local x = 1\n\nerror("boom")')
		spec.ok(res.code == 1 and spec.contains(res.stderr, "main.luau") and spec.contains(res.stderr, ":3:") and spec.contains(res.stderr, "boom"), res)
		res = sandbox:script("local t = nil\nprint(t.field)")
		spec.ok(spec.contains(res.stderr, ":2:") and spec.contains(res.stderr, "main.luau"))
	end)

	for _, c in {
		{ { "run", "nothere.luau" }, "run-missing-script" },
		{ { "bundle", "nothere.luau", "-o", "o.luau" }, "bundle-missing-entry" },
		{ { "init", "p" }, "init-without-kind" },
		{ { "compile", "nowhere" }, "compile-missing-folder" },
	} do
		spec.test(`a failure of the command line itself is one line starting error [{c[2]}]`, { story = STORY, ac = 9 }, function(t)
			-- A failure of the command line itself (not of a script) is one line starting `error:`.
			local sandbox = t.sandbox()
			local res = sandbox:neoc(c[1])
			spec.eq(res.code, 1, res)
			local lines = nonblank(spec, res.stderr)
			spec.ok(#lines == 1 and spec.startswith(lines[1], "error: "), res)
		end)
	end

	spec.test("module permission and configuration failures carry stable codes", { story = STORY, ac = 10 }, function(t)
		-- Module, permission, configuration and payload failures carry a stable code (`neoc::E0001` module not found, `E0002` corrupt payload, `E0004` permission denied, `E0005` unknown allowed module, `E0006` configuration).
		local sandbox = t.sandbox()
		spec.has(sandbox:script('require("nothing_here")').stderr, "neoc::E0001")
		spec.has(sandbox:script('require("@neoc/fs")').stderr, "neoc::E0004")
		spec.has(sandbox:script("print(1)", { "--allow", "@neoc/fz" }).stderr, "neoc::E0005")
		sandbox:write("neoc.json", "{ bad")
		spec.has(sandbox:run({ "main.luau" }).stderr, "neoc::E0006")
		proc.remove(sandbox:path("neoc.json"))
		-- a payload whose trailer is damaged
		sandbox:write("app/main.luau", 'print("hi")')
		spec.eq(sandbox:neoc({ "compile", "app" }).code, 0)
		local data = proc.read(sandbox.work .. "/app/app")
		local broken = sandbox.root .. "/broken"
		proc.write(broken, string.sub(data, 1, -5) .. "\0\0\0\0", "755")
		local res = sandbox:neoc({}, { exe = broken, cwd = sandbox.root })
		spec.ok(res.code == 1 and spec.contains(res.stderr, "neoc::E0002") and spec.contains(res.flat_stderr, "payload corrupt"), res)
	end)

	spec.test("e0003 engine start up", {
		story = STORY,
		ac = 10,
		skip = "an engine start-up failure cannot be provoked from outside the process (no input makes the engine fail to start)",
	}, function(t)
		-- `E0003` engine start-up.
	end)
end
