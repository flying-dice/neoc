-- Interpreter probe, not a graded workload: table-heavy work (allocate records, read and write fields, an
-- integer-keyed array and a string-keyed map, `table.insert` and `#`), no I/O and no library beyond `table`.
-- One operation is `n` rounds (default 200) of 10,000 records, so `iters=1 warm=0` times it once.
local bench = require("./bench")

local options = bench.options()
local n = tonumber(options.n) or 200
local keys = {}
for i = 1, 64 do
	keys[i] = "k" .. i
end

local function work(): number
	local acc = 0
	for _ = 1, n do
		local list = {}
		for i = 1, 10000 do
			table.insert(list, { id = i, value = i * 2, tag = keys[i % 64 + 1] })
		end
		local map = {}
		for i = 1, #list do
			local record = list[i]
			record.value += record.id
			map[record.tag] = (map[record.tag] or 0) + record.value
		end
		for _, key in keys do
			acc += map[key]
		end
	end
	return acc
end

bench.run(options, work, function(acc)
	return string.format("%.17g", acc)
end)
