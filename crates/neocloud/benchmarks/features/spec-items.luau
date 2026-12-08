--!nocheck
-- The tests of a spec suite and the acceptance criteria each encodes, without running any of them. bench.luau reads it.
--
-- bench.luau runs it from a scratch root: spec/harness/proc.luau finds the repository from the entry script's folder, so
-- bench.spec_items copies spec/ to a temporary folder, puts this file there as spec/items.luau and links the checkout's
-- other folders beside it. Run by hand the same way, or through `bench.luau validate`:
--
--   lute run <root>/spec/items.luau <neoc|neocloud>
--
-- Prints {"suite": S, "items": [{"id": "<suite>/<file>::<name>", "criteria": [[project, story, ac], ...]}]} as JSON. It loads
-- the suite's spec files the way spec/run.luau does (each index entry, in order) but hands them a scope whose `test`
-- only records the registration; `story`, `ac` and `also` are read as spec/harness/spec.luau's `refs` reads them. The ids are
-- the ones `spec/run.luau`'s `--receipts`, `--id` and `--list` use.

local json = require("@std/json")
local process = require("@lute/process")
local spec = require("./harness/spec")

local function refs(meta)
	local out = {}
	if meta.story == nil then
		error("no story marker")
	end
	local project, sid = meta.story[1], meta.story[2]
	local ac = meta.ac
	if ac == nil then
		error("story marker needs ac = <criterion number>")
	end
	if type(ac) == "number" then
		ac = { ac }
	end
	for _, n in ac do
		table.insert(out, { project, tostring(sid), n })
	end
	for _, extra in meta.also or {} do
		table.insert(out, { extra[1], tostring(extra[2]), extra[3] })
	end
	return out
end

local suite = process.args[2]
if suite ~= "neoc" and suite ~= "neocloud" then
	print("usage: items.luau <neoc|neocloud>")
	process.exit(2)
end

local index = if suite == "neoc" then require("./neoc/index") else require("./neocloud/index")
local items = {}
for _, entry in index do
	local scope = spec.scope(entry[1])
	local recording = setmetatable({}, { __index = scope })
	function recording.test(name, meta, _fn)
		table.insert(items, { id = `{suite}/{entry[1]}::{name}`, criteria = refs(meta or {}) })
	end
	entry[2]()(recording)
end
print(json.serialize({ suite = suite, items = items }))
process.exit(0)
