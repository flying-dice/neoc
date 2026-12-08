--!nonstrict
-- scripts/lute.sh run crates/neocloud/benchmarks/features/test_coverage_check.luau
local t = require("../../../neoc/benchmarks/lib/unittest")
local coverage_check = require("./coverage_check")

local MAP = { ["neoc/test_001_x.py::test_a_thing"] = "neoc/test_001_x::a thing" }

t.test("a published file with only old ids is the same matrix", function()
	t.assertIsNone(coverage_check.compare("a,neoc/test_001_x.py::test_a_thing\n", "a,neoc/test_001_x::a thing\n", MAP))
end)

t.test("a real difference is reported, not raised", function()
	local message = coverage_check.compare("a,neoc/test_001_x.py::test_a_thing\nb\n", "a,neoc/test_001_x::a thing\nc\n", MAP)
	t.assertTrue(string.find(message, "1 of 2 lines", 1, true))
end)

t.run()
