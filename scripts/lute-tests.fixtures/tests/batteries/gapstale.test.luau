local test = require("@std/test")

-- gaps.json lists both cases and only one still fails: GAP, with the other reported as a stale gap.
test.suite("gapstale", function(suite)
	suite:case("is not built", function(assert)
		assert.eq(1, 2)
	end)

	suite:case("was built since", function(assert)
		assert.eq(2, 2)
	end)
end)
