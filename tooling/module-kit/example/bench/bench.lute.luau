-- kit_example's Lute reference: the same work as bench.lua's encode_ints, through Lute's own library. `@std/json`'s
-- serialize writes ", " between items where the module writes ",", so the check compares both without whitespace.
-- Lute hands a script its arguments through @lute/process, so the script passes them to the harness (the kit's
-- runtime=lute among them).
local harness = require("./harness")
local json = require("@std/json")
local process = require("@lute/process")

local list = {}
for i = 1, 1000 do
	list[i] = i
end

harness.run({
	{
		name = "encode_ints",
		fn = json.serialize,
		input = list,
		check = function(text: string): string
			return (string.gsub(text, "%s", ""))
		end,
	},
}, process.args)
