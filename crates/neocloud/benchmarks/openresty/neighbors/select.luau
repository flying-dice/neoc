--!nonstrict
-- performance-neighbors.yml's select step: choose the profiles and, in check mode, require their accepted references.
-- Run from this folder (REQUESTED_PROFILE, MODE and GITHUB_OUTPUT in the environment):
--
--   scripts/lute.sh run select.luau

local pylib = require("../../../../neoc/benchmarks/lib/pylib")

local function main(_argv: { string }): number
	local operations = { "cpu", "io" }
	local requested = pylib.env("REQUESTED_PROFILE") or ""
	if requested ~= "all" then
		operations = { requested }
	end
	if pylib.env("MODE") == "check" then
		local missing = {}
		for _, op in operations do
			for _, suffix in { ".json", ".source.json" } do
				local name = `reference-github-hosted-{op}{suffix}`
				if not pylib.isFile(name) then
					table.insert(missing, name)
				end
			end
		end
		if #missing > 0 then
			error({ systemExit = `Missing accepted GitHub references: {table.concat(missing, ", ")}` }, 0)
		end
	end
	local path = pylib.env("GITHUB_OUTPUT")
	local existing = if pylib.exists(path) then pylib.read(path) else ""
	pylib.write(path, existing .. "operations=" .. pylib.dumps(pylib.array(operations)) .. "\n")
	return 0
end

if pylib.isMain("select.luau") then
	pylib.exit(main)
end

return { main = main }
