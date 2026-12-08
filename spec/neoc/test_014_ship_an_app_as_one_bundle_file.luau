--!nocheck
-- Story 014: Ship an app as one bundle file.

local proc = require("../harness/proc")

local STORY = { "neoc", "014" }

local APP = {
	["main.luau"] = 'local h = require("helper")\nlocal d = require("lib.deep")\nprint(h, d)',
	["helper.luau"] = 'print("helper runs")\nreturn "H"',
	["lib/deep.luau"] = 'return require("helper") .. "D"',
}

local function build(sandbox: any, files: any?, entry: string?, out: string?): any
	sandbox:writeAll(files or APP)
	return sandbox:neoc({ "bundle", entry or "main.luau", "-o", out or "app.luau" })
end

--- The parsed header comment (`--[[neoc-bundle 1\n<json>\n]]`).
local function header(spec: any, text: string): any
	local first = "--[[neoc-bundle 1\n"
	spec.ok(string.sub(text, 1, #first) == first, string.sub(text, 1, 200))
	local close = string.find(text, "\n]]", #first + 1, true)
	spec.ok(close ~= nil, string.sub(text, 1, 200))
	return spec.json.deserialize(string.sub(text, #first + 1, close - 1))
end

--- A folder with nothing around it: no neoc.json above it, no neighbours.
local function elsewhere(sandbox: any): string
	local dir = sandbox.root .. "/elsewhere"
	proc.mkdirp(dir)
	return dir
end

local function sortedList(list: any): { string }
	local out = {}
	for _, v in list do
		table.insert(out, v)
	end
	table.sort(out)
	return out
end

return function(spec)
	spec.test("bundle writes one file with the script and every literally required file", { story = STORY, ac = 1 }, function(t)
		-- `neoc bundle main.luau -o app.luau` writes one `.luau` file that holds the script and every Luau file it requires by a literal `require("name")`, found through `package.path`, and prints `built app.luau`.
		local sandbox = t.sandbox()
		local res = build(sandbox)
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "built app.luau", res)
		local text = sandbox:read("app.luau")
		spec.ok(spec.contains(text, 'print("helper runs")') and spec.contains(text, 'return require("helper") .. "D"') and spec.contains(text, "print(h, d)"))
	end)

	spec.test("the bundle runs alone and each file runs once", { story = STORY, ac = 2 }, function(t)
		-- `neoc run app.luau` runs the bundle with no `LUA_PATH` and no neighbouring files, and each bundled file runs once however often it is required.
		local sandbox = t.sandbox()
		spec.eq(build(sandbox).code, 0)
		local alone = elsewhere(sandbox)
		proc.write(alone .. "/app.luau", sandbox:read("app.luau"))
		local res = sandbox:run({ "app.luau" }, { cwd = alone })
		spec.eq(res.code, 0, res)
		spec.eq(spec.lines(res.stdout), { "helper runs", "H\tHD" }, res) -- helper once, though required twice
	end)

	spec.test("requires of builtin modules inside a bundle are checked", { story = STORY, ac = 3 }, function(t)
		-- `@neoc/*` and native requires inside a bundle go to the loaders as always, and are checked against the allowed modules.
		local sandbox = t.sandbox()
		sandbox:write("main.luau", 'print((pcall(require, "@neoc/json")))\nprint((pcall(require, "@neoc/fs")))')
		spec.eq(sandbox:neoc({ "bundle", "main.luau", "-o", "app.luau" }).code, 0)
		local alone = elsewhere(sandbox)
		proc.write(alone .. "/app.luau", sandbox:read("app.luau"))
		spec.eq(spec.words(sandbox:run({ "app.luau" }, { cwd = alone }).stdout), { "false", "false" })
		spec.eq(spec.words(sandbox:run({ "--allow", "@neoc/json", "app.luau" }, { cwd = alone }).stdout), { "true", "false" })
	end)

	spec.test("a native require inside a bundle is checked and loaded from disk", { story = STORY, ac = 3, tags = { "native" } }, function(t)
		-- ...and native requires inside a bundle go to the loaders as always.
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local alone = elsewhere(sandbox)
		sandbox:putNative(libs:good(), nil, alone)
		sandbox:write("main.luau", 'print(require("./hello_native").add(3, 4))')
		spec.eq(sandbox:neoc({ "bundle", "main.luau", "-o", alone .. "/app.luau" }).code, 0)
		local denied = sandbox:run({ "app.luau" }, { cwd = alone })
		spec.ok(denied.code == 1 and spec.contains(denied.output, "permission denied"), denied)
		local ok = sandbox:run({ "--allow", "hello_native", "app.luau" }, { cwd = alone })
		spec.ok(ok.code == 0 and spec.trim(ok.stdout) == "7", ok)
	end)

	spec.test("no native library is ever written into a bundle", { story = STORY, ac = 4, tags = { "native" } }, function(t)
		-- No native library is ever written into a bundle.
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		sandbox:putNative(libs:good())
		sandbox:write("main.luau", 'print(require("./hello_native").add(3, 4))')
		sandbox:write("neoc.json", '{ "allow": ["hello_native"] }')
		local res = sandbox:neoc({ "bundle", "main.luau", "-o", "app.luau" })
		spec.eq(res.code, 0, res)
		local data = proc.read(sandbox.work .. "/app.luau")
		local lib = proc.read(libs:good())
		spec.ok(#data < 4096 and 4096 < #lib and not spec.contains(data, string.sub(lib, 1, 64)))
	end)

	spec.test("the header carries neoc json allow and neocloud json without main or entry", { story = STORY, ac = 5 }, function(t)
		-- The bundle's header comment carries the project's manifest: `neoc.json`'s `allow`, and the contents of a `neocloud.json` beside the script (without `main` or `entry`).
		local sandbox = t.sandbox()
		sandbox:write("neoc.json", '{ "allow": ["@neoc/time", "@neoc/json"] }')
		sandbox:write("neocloud.json", '{"name": "demo", "version": "1.0.0", "main": "main.luau", "entry": "main.luau", "apis": ["kv"], "cron": [{"every": "1m"}]}')
		spec.eq(build(sandbox).code, 0)
		local head = header(spec, sandbox:read("app.luau"))
		spec.eq(sortedList(head.allow), { "@neoc/json", "@neoc/time" })
		spec.ok(head.name == "demo" and head.version == "1.0.0" and spec.same(head.apis, { "kv" }) and spec.same(head.cron, { { every = "1m" } }))
		spec.ok(head.main == nil and head.entry == nil)
	end)

	spec.test("the header is information for a host and grants nothing to neoc run", { story = STORY, ac = 6 }, function(t)
		-- The header is information for a host such as NeoCloud: `neoc run app.luau` takes its permissions from flags, the nearest `neoc.json` and the prompt, as for any script.
		local sandbox = t.sandbox()
		sandbox:write("neoc.json", '{ "allow": ["@neoc/time"] }')
		sandbox:write("main.luau", 'require("@neoc/time")\nprint("RA" .. "N")')
		spec.eq(sandbox:neoc({ "bundle", "main.luau", "-o", "app.luau" }).code, 0)
		spec.has(header(spec, sandbox:read("app.luau")).allow, "@neoc/time")
		local alone = elsewhere(sandbox)
		proc.write(alone .. "/app.luau", sandbox:read("app.luau"))
		local refused = sandbox:run({ "app.luau" }, { cwd = alone }) -- the header says @neoc/time; no flag and no neoc.json says it
		spec.ok(refused.code == 1 and not spec.contains(refused.stdout, "RAN") and spec.contains(refused.output, "permission denied"), refused)
		spec.eq(sandbox:run({ "--allow", "@neoc/time", "app.luau" }, { cwd = alone }).code, 0)
		spec.eq(sandbox:run({ "app.luau" }).code, 0) -- where a nearest neoc.json allows it
	end)

	spec.test("a missing entry stops the bundle step naming it", { story = STORY, ac = 7 }, function(t)
		-- A missing entry ... stops the bundle step with an error that names the file.
		local sandbox = t.sandbox()
		local res = sandbox:neoc({ "bundle", "nothere.luau", "-o", "x.luau" })
		spec.ok(res.code == 1 and spec.contains(res.stderr, "nothere.luau") and not sandbox:exists("x.luau"), res)
	end)

	spec.test("a required file that is not utf8 stops the bundle step naming it", { story = STORY, ac = 7 }, function(t)
		-- ...or a required file that is not UTF-8 text, stops the bundle step with an error that names the file.
		local sandbox = t.sandbox()
		sandbox:write("main.luau", 'require("binary")')
		sandbox:write("binary.luau", "\xff\xfe\x00\x01")
		local res = sandbox:neoc({ "bundle", "main.luau", "-o", "x.luau" })
		spec.ok(res.code == 1 and spec.contains(res.stderr, "binary.luau") and spec.contains(res.stderr, "UTF-8"), res)
	end)

	spec.test("a computed require is not bundled and the bundle step says so", { story = STORY, ac = 8 }, function(t)
		-- A Luau file required in a way that is not a literal name (a computed name) is not in the bundle, and the bundle step says so.
		local sandbox = t.sandbox()
		sandbox:write("main.luau", 'local kind = "he" .. "lper"\n-- require("in_a_comment")\nlocal h = require("mod_" .. kind)\nlocal ok = require("helper")')
		sandbox:write("mod_helper.luau", 'return "computed target"')
		sandbox:write("helper.luau", 'return "literal target"')
		local res = sandbox:neoc({ "bundle", "main.luau", "-o", "app.luau" })
		spec.eq(res.code, 0, res)
		spec.has(res.stderr, "warning: main.luau:3: require with a computed name")
		spec.hasnt(res.stderr, "main.luau:2") -- a require in a comment is not warned about
		local text = sandbox:read("app.luau")
		spec.ok(not spec.contains(text, "computed target") and spec.contains(text, "literal target"))
	end)

	spec.test("a path assigned at run time is not bundled and the bundle step says so", { story = STORY, ac = 8 }, function(t)
		-- ...(a path assigned at run time) is not in the bundle, and the bundle step says so.
		local sandbox = t.sandbox()
		sandbox:write("main.luau", 'package.path = "./extra/?.luau;" .. package.path\nlocal m = require("only_there")')
		sandbox:write("extra/only_there.luau", 'return "found only through the assigned path"')
		local res = sandbox:neoc({ "bundle", "main.luau", "-o", "app.luau" })
		spec.eq(res.code, 0, res)
		spec.hasnt(sandbox:read("app.luau"), "only through the assigned path")
		spec.ok(spec.contains(res.stderr, "package.path") and spec.contains(res.stderr, "warning"))
	end)
end
