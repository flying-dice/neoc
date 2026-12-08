--!nocheck
-- Story 032: Every runtime API is typed in my editor.

local proc = require("../harness/proc")

local STORY = { "neoc", "032" }
local TYPES = ".neoc/types"

local function sorted(list: { string }): { string }
	local out = table.clone(list)
	table.sort(out)
	return out
end

--- The files (not folders) under `root`, relative and sorted.
local function files(root: string): { string }
	local out = {}
	for _, rel in proc.tree(root) do
		if proc.isFile(`{root}/{rel}`) then
			table.insert(out, rel)
		end
	end
	return sorted(out)
end

return function(spec)
	spec.test("every module has one luau file reached by its alias", { story = STORY, ac = 1 }, function(t)
		-- Every runtime module has a type definition file, one Luau file per module, reached by the alias `require` uses: `neoc/<m>.luau` for each `@neoc/<m>`, `lute/<m>.luau` for each `@lute/<m>`, and `globals.d.luau` for the globals neoc adds to Luau's own (`_NEOC_ARGS`).
		local sandbox = t.sandbox()
		local res = sandbox:neoc({ "types" })
		spec.eq(res.code, 0, res)
		local types = `{sandbox.work}/{TYPES}`
		for _, module in { "fs", "http", "json", "process", "time", "thread", "workers" } do
			local text = proc.read(`{types}/neoc/{module}.luau`)
			spec.startsWith(text, "--!strict\n", module)
			spec.has(text, `require("@neoc/{module}")`, module)
			spec.endsWith(spec.trim(text), `return {module}`, module)
		end
		for _, rel in { "fs.luau", "process.luau", "net/init.luau", "time.luau" } do
			spec.ok(proc.isFile(`{types}/lute/{rel}`), rel)
		end
		spec.has(proc.read(`{types}/globals.d.luau`), "declare _NEOC_ARGS: { string }?")
	end)

	spec.test("neoc types writes the set into the project and replaces it whole", { story = STORY, ac = 3 }, function(t)
		-- `neoc types [DIR]` writes it into `DIR/.neoc/types/` (with a `VERSION` file), replacing that folder whole.
		local sandbox = t.sandbox()
		local project = sandbox.work .. "/proj"
		local types = `{project}/{TYPES}`
		proc.mkdirp(types .. "/neoc")
		proc.write(types .. "/neoc/gone.luau", "old")
		local res = sandbox:neoc({ "types", "proj" })
		spec.eq(res.code, 0, res)
		spec.ok(spec.contains(res.stdout, "type definition files in") and spec.contains(res.stdout, ".luaurc"), res)
		spec.ok(not proc.exists(types .. "/neoc/gone.luau"), "the old set is gone")
		local version = spec.trim(proc.read(types .. "/VERSION"))
		spec.ok(version ~= "" and string.match(version, "^%d") ~= nil, version)
		-- nothing but the folder itself is written into the project
		local inside = {}
		for _, rel in files(types) do
			table.insert(inside, `{TYPES}/{rel}`)
		end
		spec.eq(files(project), sorted(inside))
		-- a second run writes the same set
		local before = {}
		for _, rel in files(types) do
			before[rel] = proc.read(`{types}/{rel}`)
		end
		spec.eq(sandbox:neoc({ "types", "proj" }).code, 0)
		local after = {}
		for _, rel in files(types) do
			after[rel] = proc.read(`{types}/{rel}`)
		end
		spec.eq(after, before)
	end)
end
