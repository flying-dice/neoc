-- Interpreter probe, not a graded workload: a plain numeric loop (arithmetic on locals, no calls, no allocation).
-- One operation is the whole loop of `n` iterations (default 5e7), so `iters=1 warm=0` times it once.
local bench = require("./bench")

local options = bench.options()
local n = tonumber(options.n) or 50000000

local function work(): number
	local s, x = 0, 3
	for i = 1, n do
		s = s + i * x - (s // 7)
	end
	return s
end

bench.run(options, work, function(s)
	return string.format("%.17g", s)
end)
