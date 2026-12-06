local test = require("@std/test")

test.suite("fixture", function(suite)
	suite:case("passes first", function(assert)
		assert.eq(1 + 1, 2)
	end)

	suite:case("fails on purpose", function()
		-- `@std/test`'s assertions find their caller with `debug.info`, which neoc offers from step 3 of story 030;
		-- until then this raises the failure record an assertion raises, as `assert.eq(1, 2)` would.
		error({ __tag = "assertion", assertion = "eq", msg = "1 ~= 2", filename = "tests/std/fail.test.luau", linenumber = 11 })
	end)
end)
