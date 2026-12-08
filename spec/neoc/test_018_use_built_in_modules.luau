--!nocheck
-- Story 018: Use the built-in modules for common needs (and the catalogue of design 006).

local proc = require("../harness/proc")

local STORY = { "neoc", "018" }

local LOAD_ALL = [[
local failed = {}
for _, name in ipairs({%s}) do
  local ok, err = pcall(require, name)
  if not ok then failed[#failed + 1] = name .. ": " .. string.sub(tostring(err), 1, 120) end
end
print("failed:" .. #failed)
for _, f in ipairs(failed) do print(f) end
]]

local function luaList(names: { string }): string
	local items = {}
	for _, n in names do
		table.insert(items, `"{n}"`)
	end
	return table.concat(items, ", ")
end

--- Module names from the vault's catalogue design, by the group each had before `@neoc/*`: { std = {...}, lib = {...} }.
local function catalogue(spec: any): { [string]: { string } }
	local text = proc.read(proc.repo .. "/crates/neoc/requirements/designs/006-built-in-module-catalogue.md")
	local names = { std = {}, lib = {} }
	local current = nil
	for _, line in spec.split(text, "\n") do
		if string.sub(line, 1, 4) == "### " then
			current = nil
			for _, group in { "std", "lib" } do
				if spec.contains(line, "(formerly `" .. group .. ":`)") then
					current = group
				end
			end
		elseif current then
			local name = string.match(line, "^| `(@neoc/[%l%d_]+)` |")
			if name then
				table.insert(names[current], name)
			end
		end
	end
	return names
end

return function(spec)
	local CATALOGUE = catalogue(spec)
	local ALL = {}
	for _, group in { "std", "lib" } do
		for _, n in CATALOGUE[group] do
			table.insert(ALL, n)
		end
	end

	spec.test("the catalogue lists forty four modules under neoc", { story = STORY, ac = 1 }, function(t)
		-- Built-in modules are required as `@neoc/<name>` (for example `@neoc/fs`, `@neoc/http`, `@neoc/json`, `@neoc/unicode`, `@neoc/test`), beside Lute's `@std/*`; the catalogue lists all 44.
		local sandbox = t.sandbox()
		spec.eq({ std = #CATALOGUE.std, lib = #CATALOGUE.lib }, { std = 11, lib = 33 })
		local unique = {}
		for _, n in ALL do
			unique[n] = true
		end
		local uniqueCount = 0
		for _ in unique do
			uniqueCount += 1
		end
		spec.ok(#ALL == 44 and uniqueCount == 44)
		for _, example in { "@neoc/fs", "@neoc/http", "@neoc/json", "@neoc/unicode", "@neoc/test" } do
			spec.has(ALL, example)
		end
		-- beside Lute's own library, which needs no grant
		local res = sandbox:script('print(type(require("@neoc/json")), type(require("@std/json").serialize))', { "--allow", "@neoc/json" })
		spec.eq(res.code, 0, res)
		spec.eq(spec.words(res.stdout), { "table", "function" }, res)
		-- no other scope or namespace: a `vnd:` name is an unknown module like any other
		res = sandbox:script('require("vnd:toml")', { "--allow", "vnd:toml" })
		spec.ne(res.code, 0, res)
	end)

	spec.test("neoc is a reserved mount a project alias cannot shadow", { story = STORY, ac = 2 }, function(t)
		-- `@neoc` is a reserved mount of Luau's require-by-string, as `@std`, `@batteries` and `@lute` are: a project's own `neoc` alias (`.luaurc`, `.config.luau`) never shadows it, and a module required twice is the same table.
		local sandbox = t.sandbox()
		sandbox:write(".luaurc", '{ "aliases": { "neoc": "./mine" } }')
		sandbox:write("mine/json.luau", 'return "mine"')
		local res = sandbox:script(
			'local j = require("@neoc/json")\nprint(type(j), j == require("@neoc/json"), j == require("@NEOC/json"))',
			{ "--allow", "@neoc/json" }
		)
		spec.eq(res.code, 0, res)
		spec.eq(spec.words(res.stdout), { "table", "true", "true" }, res)
	end)

	spec.test("a builtin module is granted by its neoc name", { story = STORY, ac = 3 }, function(t)
		-- A built-in module follows the same permission rules as any other module: it is granted by its `@neoc/` name (`--allow @neoc/fs`, `NEOC_ALLOW`, `neoc.json`), asked about as it is about to load, and refused when it is not granted.
		local sandbox = t.sandbox()
		local probe = 'print((pcall(require, "@neoc/json")))'
		local refused = sandbox:script(probe, { "--no-prompt" })
		spec.eq(refused.code, 0, refused)
		spec.eq(spec.words(refused.stdout), { "false" }, refused)
		spec.eq(spec.words(sandbox:script(probe, { "--allow", "@neoc/json" }).stdout), { "true" })
		spec.eq(spec.words(sandbox:script(probe, nil, { env = { NEOC_ALLOW = "@neoc/json" } }).stdout), { "true" })
		sandbox:write("neoc.json", '{ "allow": ["@neoc/json"] }')
		spec.eq(spec.words(sandbox:script(probe).stdout), { "true" })
		-- the refusal names the module as it is granted
		local res = sandbox:script('require("@neoc/fs")', { "--no-prompt" })
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, 'permission denied for module "@neoc/fs"'), res)
	end)

	spec.test("a former name is gone and says the new one", { story = STORY, ac = 4 }, function(t)
		-- The former names (`std:fs`, `lib:json`) are gone, with no alias: requiring one is an error that says the new name (`std:fs is now @neoc/fs`).
		local sandbox = t.sandbox()
		for _, c in { { "std:fs", "@neoc/fs" }, { "lib:json", "@neoc/json" } } do
			local old, new = c[1], c[2]
			local res = sandbox:script(`require("{old}")`, { "--allow", new })
			spec.ok(res.code == 1 and spec.contains(res.flat_stderr, `{old} is now {new}`), res)
			-- granting the old name grants nothing, and says the new one
			res = sandbox:script("print(1)", { "--allow", old })
			spec.ok(res.code == 1 and spec.contains(res.flat_stderr, `{old} is now {new}`), res)
		end
	end)

	for _, group in { "std", "lib" } do
		spec.test(`every module of the catalogue is present and requirable with allow [{group}]`, { story = STORY, ac = 5 }, function(t)
			-- Every module of the catalogue is present in the released binary.
			local sandbox = t.sandbox()
			local names = CATALOGUE[group]
			local res = sandbox:script(string.format(LOAD_ALL, luaList(names)), { "--allow", table.concat(names, ",") })
			spec.ok(res.code == 0 and spec.lines(res.stdout)[1] == "failed:0", res)
		end)
	end

	spec.test("a builtin module needs nothing installed beyond neoc", { story = STORY, ac = 6 }, function(t)
		-- A built-in module needs nothing installed on the machine beyond neoc (a module that talks to a service, such as `@neoc/http` to a server, needs that service).
		local sandbox = t.sandbox()
		local res = sandbox:script(string.format(LOAD_ALL, luaList(ALL)), { "--allow", table.concat(ALL, ",") }, { env = { PATH = "/usr/bin:/bin", DOCKER_HOST = false } })
		spec.ok(res.code == 0 and spec.lines(res.stdout)[1] == "failed:0", res) -- loading needs no service; only use does
	end)

	spec.test("a builtin that does not exist lists the closest names", { story = STORY, ac = 7 }, function(t)
		-- A built-in module that does not exist is an error that lists the closest names.
		local sandbox = t.sandbox()
		for _, c in { { "@neoc/jsn", "@neoc/json" }, { "@neoc/fz", "@neoc/fs" }, { "@neoc/regx", "@neoc/regex" } } do
			local res = sandbox:script(`require("{c[1]}")`)
			spec.ok(res.code == 1 and spec.contains(res.flat_stderr, `did you mean "{c[2]}"`), res)
			spec.has(res.stderr, "neoc::E0001", res)
		end
	end)
end
