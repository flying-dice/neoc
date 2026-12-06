local test = require("@std/test")

-- Fails only the case gaps.json lists for it: GAP, and the run still exits 0.
test.suite("gap", function(suite)
	suite:case("passes", function(assert)
		assert.eq(1 + 1, 2)
	end)

	suite:case("is not built", function(assert)
		assert.eq(1, 2)
	end)
end)
