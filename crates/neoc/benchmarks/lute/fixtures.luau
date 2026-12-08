--!nonstrict
-- The paired workloads' inputs, generated the same way for every run: two JSON documents (about 4 KB and 512 KB)
-- and a tree of 50 small Luau modules. Deterministic (seeded with Python's Mersenne Twister, lib/pyrandom.luau, so the
-- bytes and digests are the ones the Python generator produced), so a run's fixture digests identify its inputs.

local pylib = require("../lib/pylib")
local pyrandom = require("../lib/pyrandom")

local fixtures = {}

local DOCUMENT_SIZES = { { "doc-4k.json", 4 * 1024 }, { "doc-512k.json", 512 * 1024 } }
local GROUPS = 5
local LEAVES_PER_GROUP = 9 -- 5 group modules + 45 leaves = 50 modules under the root

local WORDS = { "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel", "india", "juliett", "kilo", "lima", "mike", "november", "oscar", "papa", "quebec", "romeo", "sierra", "tango", "uniform", "victor" }
local TEXT = { "plain ascii", "naïve café", "Zürich straße", "日本語のテキスト", "emoji 🙂 inside", 'tab\tand "quotes"', "back\\slash", "line\nbreak" }

local function record(rng, index: number)
	local name = rng:choice(WORDS) .. " " .. rng:choice(WORDS)
	local active = rng:random() < 0.5
	local score = pylib.float(pylib.round(rng:uniform(-1000, 1000), 3))
	local count = rng:randint(0, 1000000)
	local note = rng:choice(TEXT)
	local tags = pylib.array()
	for _ = 1, rng:randint(0, 4) do
		table.insert(tags, rng:choice(WORDS))
	end
	local lat = pylib.float(pylib.round(rng:uniform(-90, 90), 5))
	local lon = pylib.float(pylib.round(rng:uniform(-180, 180), 5))
	local label = rng:choice(WORDS)
	local history = pylib.array()
	for _ = 1, rng:randint(0, 3) do
		local at = 1700000000 + rng:randint(0, 10000000)
		local delta = rng:randint(-50, 50)
		table.insert(history, pylib.ordered({ at = at, delta = delta }, { "at", "delta" }))
	end
	return pylib.ordered({
		id = index,
		name = name,
		active = active,
		score = score,
		count = count,
		note = note,
		tags = tags,
		parent = if index % 7 == 0 then pylib.null else index // 2,
		location = pylib.ordered({ lat = lat, lon = lon, label = label }, { "lat", "lon", "label" }),
		history = history,
	}, { "id", "name", "active", "score", "count", "note", "tags", "parent", "location", "history" })
end

local DUMPS = { compact = true, asciiOnly = false }

--- A JSON document of records, compact, just over `size` bytes of UTF-8.
function fixtures.document(size: number): string
	local rng = pyrandom.new(size)
	local records = pylib.array()
	local total = #'{"version":1,"records":[]}'
	while total < size do
		local rec = record(rng, #records)
		table.insert(records, rec)
		total += #pylib.dumps(rec, DUMPS) + 1
	end
	return pylib.dumps(pylib.ordered({ version = 1, records = records }, { "version", "records" }), DUMPS)
end

--- {relative path: source} for `tree/root.luau` and the 50 modules under it.
function fixtures.module_tree()
	local files = {}
	local group_names = {}
	for g = 1, GROUPS do
		table.insert(group_names, `g{g}`)
	end
	for g, group in group_names do
		local leaves = {}
		for leaf = 1, LEAVES_PER_GROUP do
			local value = g * 100 + leaf
			files[`tree/{group}_leaves/m{leaf}.luau`] = `local m = \{ value = {value} }\nfunction m.get(): number\n\treturn m.value\nend\nreturn m\n`
			table.insert(leaves, `\trequire("./{group}_leaves/m{leaf}"),\n`)
		end
		files[`tree/{group}.luau`] = "local leaves = {\n"
			.. table.concat(leaves)
			.. "}\n"
			.. "local group = { count = #leaves + 1 }\n"
			.. "function group.total(): number\n"
			.. "\tlocal sum = 0\n\tfor _, leaf in leaves do\n\t\tsum += leaf.get()\n\tend\n\treturn sum\nend\n"
			.. "return group\n"
	end
	local requires = {}
	for _, group in group_names do
		table.insert(requires, `\trequire("./{group}"),\n`)
	end
	files["tree/root.luau"] = "local groups = {\n"
		.. table.concat(requires)
		.. "}\n"
		.. "local tree = { count = 0 }\n"
		.. "for _, group in groups do\n\ttree.count += group.count\nend\n"
		.. "function tree.total(): number\n"
		.. "\tlocal sum = 0\n\tfor _, group in groups do\n\t\tsum += group.total()\n\tend\n\treturn sum\nend\n"
		.. "return tree\n"
	return files
end

--- Write every fixture under `directory`; returns {relative path: sha256} of what was written, sorted by path.
function fixtures.write(directory: string)
	local files = {}
	for _, entry in DOCUMENT_SIZES do
		files[entry[1]] = fixtures.document(entry[2])
	end
	for name, text in fixtures.module_tree() do
		files[name] = text
	end
	local digests, order = {}, {}
	for _, name in pylib.sortedKeys(files) do
		local path = directory .. "/" .. name
		pylib.mkdirs(pylib.dirname(path))
		pylib.write(path, files[name])
		digests[name] = pylib.sha256(files[name])
		table.insert(order, name)
	end
	return pylib.ordered(digests, order)
end

return fixtures
