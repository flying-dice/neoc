--!nonstrict
-- scripts/lute.sh run crates/neocloud/benchmarks/features/test_cli_cases.luau
local pylib = require("../../../neoc/benchmarks/lib/pylib")
local t = require("../../../neoc/benchmarks/lib/unittest")
local cli_cases = require("./cli_cases")

local function report(environment)
	local pairs_ = pylib.array({ 1, 2, 3 })
	return {
		schema = 1,
		environment = environment,
		rounds = 3,
		cases = {
			["cli-inline"] = { valid = true, fixture = "f", pairs_ns = pairs_, median_ns = { neoc = 1000000, openresty = 1000000 } },
		},
	}
end

t.test("a pre-port reference with environment.python is compared without it", function()
	local reference = pylib.loads('{"runner": "r", "python": "3.12.1"}')
	local candidate = pylib.loads('{"runner": "r"}')
	t.assertEqual(#cli_cases.grade(report(reference), report(candidate), 0.15, 0), 0)
end)

t.test("any other environment difference still fails", function()
	local reference = pylib.loads('{"runner": "r", "python": "3.12.1"}')
	local candidate = pylib.loads('{"runner": "other"}')
	local problems = cli_cases.grade(report(reference), report(candidate), 0.15, 0)
	t.assertEqual(#problems, 1)
	t.assertStartsWith(problems[1], "CLI reference requires matching environment")
end)

t.run()
