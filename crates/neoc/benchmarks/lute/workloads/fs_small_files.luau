-- `@lute/fs` on small files: each operation writes a 1 KiB file (open "w", write, close) and reads it back (open
-- "r", read, close), cycling over eight names in the working directory.
local bench = require("./bench")
local fs = require("@lute/fs")

local options = bench.options()
local payload = string.rep("0123456789abcdef", 64)
local names = {}
for i = 1, 8 do
	names[i] = string.format("small-%d.txt", i)
end

local n = 0
bench.run(options, function()
	n = n % #names + 1
	local name = names[n]
	local out = fs.open(name, "w")
	fs.write(out, payload .. name)
	fs.close(out)
	local input = fs.open(name, "r")
	local text = fs.read(input)
	fs.close(input)
	return text
end, function(text)
	return string.format("%d %s", #text, text)
end)
