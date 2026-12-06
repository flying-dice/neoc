local test = require("@std/test")

-- Fails the case gaps.json lists for it and one it does not: FAIL, naming the one outside the gap.
test.suite("gapmore", function(suite)
	suite:case("is not built", function(assert)
		assert.eq(1, 2)
	end)

	suite:case("regressed", function(assert)
		assert.eq(3, 4)
	end)
end)
