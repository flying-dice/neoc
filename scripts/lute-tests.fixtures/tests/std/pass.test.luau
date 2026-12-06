local test = require("@std/test")

test.suite("fixture", function(suite)
	suite:case("passes", function(assert)
		assert.eq(1 + 1, 2)
	end)
end)
