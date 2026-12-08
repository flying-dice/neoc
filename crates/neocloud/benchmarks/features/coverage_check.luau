--!nonstrict
-- Compare the published coverage matrix with the one `bench.luau validate` just computed:
--
--   scripts/lute.sh run crates/neocloud/benchmarks/features/coverage_check.luau PUBLISHED.csv COMPUTED.csv
--
-- Identical (after the published file's pytest node ids are renamed through spec/pytest-ids.json, as the accepted
-- references' were) prints nothing and exits 0. Otherwise it reports the difference as a warning (`::warning` under GitHub
-- Actions) and still exits 0: the published file is a reference, promoted only from a `main` calibration run, so it can
-- lag the inventory.

local pylib = require("../../../neoc/benchmarks/lib/pylib")

local HERE = pylib.dirname(pylib.resolve((debug.info(1, "s"))))
local REPO = pylib.parent(HERE, 4)

local coverage_check = {}

--- The published text with each mapped pytest id replaced by its spec id (longest ids first, as a plain replacement).
function coverage_check.renamed(text: string, map: { [string]: string }): string
	local olds = pylib.sortedKeys(map)
	table.sort(olds, function(a, b)
		return #a > #b or (#a == #b and a < b)
	end)
	for _, old in olds do
		local out, start = {}, 1
		while true do
			local a, b = string.find(text, old, start, true)
			if not a then
				table.insert(out, string.sub(text, start))
				break
			end
			table.insert(out, string.sub(text, start, a - 1))
			table.insert(out, map[old])
			start = b + 1
		end
		text = table.concat(out)
	end
	return text
end

function coverage_check.compare(published: string, computed: string, map)
	local expected = coverage_check.renamed(published, map)
	if expected == computed then
		return nil
	end
	local a, b = pylib.splitlines(expected), pylib.splitlines(computed)
	local differing = 0
	for i = 1, math.max(#a, #b) do
		if a[i] ~= b[i] then
			differing += 1
		end
	end
	return `the published coverage matrix differs from the computed one in {differing} of {math.max(#a, #b)} lines (ids renamed through spec/pytest-ids.json first); promote it from a main calibration run`
end

local function main(argv: { string }): number
	local map = pylib.readJson(REPO .. "/spec/pytest-ids.json")
	local problem = coverage_check.compare(pylib.read(argv[1]), pylib.read(argv[2]), map)
	if problem then
		if pylib.env("GITHUB_ACTIONS") == "true" then
			print(`::warning title=Coverage matrix::{problem}`)
		else
			print(`warning: {problem}`)
		end
	end
	return 0
end

if pylib.isMain("coverage_check.luau") then
	pylib.exit(main)
end

return coverage_check
