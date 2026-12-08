--!nocheck
-- Story 005: Remember allowed modules in neoc.json.

local runner = require("../harness/runner")

local STORY = { "neoc", "005" }
local PROMPT_END = runner.PROMPT_END

local PROBE = 'local out = {}\nfor _, m in ipairs({"@neoc/http", "@neoc/json", "@neoc/fs"}) do\n'
	.. '  out[#out + 1] = tostring((pcall(require, m)))\nend\nprint(table.concat(out, " "))'
local FS = 'require("@neoc/fs")\nprint("RA" .. "N")'

return function(spec)
	spec.test("neoc json allow allows a module with no prompt and no flag", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("neoc.json", '{ "allow": ["@neoc/http"] }')
		sandbox:write("main.luau", 'require("@neoc/http")\nprint("RA" .. "N")')
		local r = sandbox:tty({ "run", "main.luau" }) -- at a terminal: still no prompt
		spec.ok(not spec.contains(r.text, PROMPT_END) and spec.contains(r.text, "RAN") and r.status == 0, r)
		spec.eq(sandbox:run({ "main.luau" }).code, 0)
	end)

	spec.test("the nearest neoc json from the working directory upward is used", { story = STORY, ac = 2 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("neoc.json", '{ "allow": ["@neoc/fs", "@neoc/http"] }')
		sandbox:write("a/b/main.luau", PROBE)
		local deep = sandbox.work .. "/a/b"
		-- nothing nearer: the one two levels up is used
		spec.eq(spec.words(sandbox:run({ "main.luau" }, { cwd = deep }).stdout), { "true", "false", "true" })
		-- a nearer file wins outright (it does not merge with the farther one)
		sandbox:write("a/neoc.json", '{ "allow": ["@neoc/json"] }')
		spec.eq(spec.words(sandbox:run({ "main.luau" }, { cwd = deep }).stdout), { "false", "true", "false" })
		-- the search starts from the working directory, not from the script's folder
		spec.eq(spec.words(sandbox:run({ "a/b/main.luau" }).stdout), { "true", "false", "true" })
	end)

	spec.test("allow always updates the file it found", { story = STORY, ac = 3 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("neoc.json", '{ "allow": ["@neoc/json"] }')
		sandbox:write("sub/main.luau", FS)
		local r = sandbox:tty({ "run", "main.luau" }, { cwd = sandbox.work .. "/sub", typed = { "a" } })
		spec.eq(r.status, 0, r)
		spec.eq(spec.json.deserialize(sandbox:read("neoc.json")), { allow = { "@neoc/fs", "@neoc/json" } })
		spec.ok(not sandbox:exists("sub/neoc.json"))
	end)

	spec.test("allow always creates neoc json in the working directory when there is none", { story = STORY, ac = 3 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("sub/main.luau", FS)
		local r = sandbox:tty({ "run", "main.luau" }, { cwd = sandbox.work .. "/sub", typed = { "a" } })
		spec.eq(r.status, 0, r)
		spec.eq(spec.json.deserialize(sandbox:read("sub/neoc.json")), { allow = { "@neoc/fs" } })
		spec.ok(not sandbox:exists("neoc.json"))
	end)

	spec.test("rewriting keeps other keys in place and allow sorted one per line", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write(
			"neoc.json",
			'{\n  "name": "demo",\n  "allow": ["@neoc/time", "@neoc/json"],\n'
				.. '  "extra": { "keep": [1, 2, {"deep": true}], "me": null },\n  "last": 7\n}\n'
		)
		sandbox:write("main.luau", FS)
		local r = sandbox:tty({ "run", "main.luau" }, { typed = { "a" } })
		spec.eq(r.status, 0, r)
		local text = sandbox:read("neoc.json")
		-- other keys keep their place
		local order = {}
		for _, key in { "name", "allow", "extra", "last" } do
			local i = string.find(text, `"{key}"`, 1, true)
			spec.ok(i ~= nil, text)
			table.insert(order, i)
		end
		for i = 2, #order do
			spec.ok(order[i - 1] < order[i], text)
		end
		local data = spec.json.deserialize(text)
		spec.ok(data.name == "demo" and data.last == 7, text)
		spec.eq(data.extra.keep, { 1, 2, { deep = true } })
		spec.eq(type(data.extra.me), "userdata", text) -- null stays null
		spec.eq(data.allow, { "@neoc/fs", "@neoc/json", "@neoc/time" }) -- sorted
		-- one module per line
		local lines = spec.lines(text)
		for _, module in { "@neoc/json", "@neoc/fs", "@neoc/time" } do
			local hits = {}
			for _, line in lines do
				if spec.contains(line, module) then
					table.insert(hits, line)
				end
			end
			spec.eq(#hits, 1, text)
			local bare = string.gsub(string.gsub(spec.trim(hits[1]), "^,+", ""), ",+$", "")
			spec.eq(bare, `"{module}"`, text)
		end
	end)

	for _, c in {
		{ "syntax", "{ not json" },
		{ "not-an-object", "[]" },
		{ "allow-string", '{ "allow": "@neoc/json" }' },
		{ "allow-number-item", '{ "allow": ["@neoc/json", 3] }' },
		{ "allow-object", '{ "allow": {"a": 1} }' },
	} do
		spec.test(`an invalid neoc json stops the run naming the file [{c[1]}]`, { story = STORY, ac = 5 }, function(t)
			local sandbox = t.sandbox()
			sandbox:write("neoc.json", c[2])
			local res = sandbox:script('print("started")')
			spec.ok(res.code == 1 and not spec.contains(res.stdout, "started"), res)
			spec.has(res.stderr, "neoc.json")
			spec.has(res.stderr, "neoc::E0006") -- configuration failure (story 017)
		end)
	end

	spec.test("an unknown namespaced name in the file names the file and the closest names", { story = STORY, ac = 6 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("neoc.json", '{ "allow": ["@neoc/jsn"] }')
		local res = sandbox:script('print("started")')
		spec.ok(res.code == 1 and not spec.contains(res.stdout, "started"), res)
		spec.ok(spec.contains(res.stderr, "neoc.json") and spec.contains(res.stderr, "@neoc/jsn"), res)
		spec.has(res.flat_stderr, 'did you mean "@neoc/json"')
	end)

	spec.test("a native library is allowed by its bare name", { story = STORY, ac = 7, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		sandbox:putNative(libs:good())
		sandbox:write("main.luau", 'print(require("./hello_native").add(1, 2))')
		spec.eq(sandbox:run({ "main.luau" }).code, 1)
		sandbox:write("neoc.json", '{ "allow": ["hello_native"] }')
		local res = sandbox:run({ "main.luau" })
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "3", res)
	end)
end
