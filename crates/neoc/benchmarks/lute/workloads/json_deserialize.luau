-- `@std/json` deserialize: parse the document at `doc=` once per operation.
local bench = require("./bench")
local json = require("@std/json")

local options = bench.options()
local text = bench.read(options.doc :: string)

bench.run(options, function()
	return json.deserialize(text)
end, function(value)
	return json.serialize(value)
end)
