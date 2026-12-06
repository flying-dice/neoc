-- `@std/json` serialize: write the value parsed (untimed) from the document at `doc=` once per operation.
local bench = require("./bench")
local json = require("@std/json")

local options = bench.options()
local value = json.deserialize(bench.read(options.doc :: string))

bench.run(options, function()
	return json.serialize(value)
end, function(text)
	return text
end)
