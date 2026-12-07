-- kit_example's Lute reference: the same work as bench.lua's encode_ints, through Lute's own library. `@std/json`'s
-- serialize writes ", " between items where the module writes ",", so the check compares both without whitespace.
local harness = require("./harness")
local json = require("@std/json")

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
})
