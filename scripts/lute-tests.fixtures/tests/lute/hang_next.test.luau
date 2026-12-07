-- Sorts right after hang.test.luau, and passes. When LUTE_TESTS_NEXT_MARKER names a file it writes a marker there as it
-- loads, so the scoreboard's check can see whether this file was ever started: it must not be when the file before it
-- could not be ended.
local fs = require("@std/fs")
local process = require("@lute/process")
local test = require("@std/test")

local marker = process.env.LUTE_TESTS_NEXT_MARKER
if marker then
	fs.writeStringToFile(marker, "ran\n")
end

test.suite("fixture", function(suite)
	suite:case("passes after the hang", function(assert)
		assert.eq(1 + 1, 2)
	end)
end)
