--!nonstrict
-- scripts/lute.sh run crates/neoc/benchmarks/openresty/test_ratio_gate.luau
local pylib = require("../lib/pylib")
local t = require("../lib/unittest")
local ratio_gate = require("./ratio_gate")
local bounds, grade_ratios, verdict = ratio_gate.bounds, ratio_gate.grade_ratios, ratio_gate.verdict

local function set(...)
	local s = {}
	for _, v in { ... } do
		s[v] = true
	end
	return s
end

local function ordered(pairs_)
	local t_, keys = {}, {}
	for _, p in pairs_ do
		t_[p[1]] = if p[2] == nil then pylib.null else p[2]
		table.insert(keys, p[1])
	end
	return pylib.ordered(t_, keys)
end

t.test("the criterion is one and a half with a warning at one point one", function()
	t.assertEqual({ ratio_gate.MAX_RATIO, ratio_gate.WARN_RATIO }, { 1.5, 1.1 })
	local fail, warn = bounds()
	t.assertEqual({ fail, warn }, { 1.5, 1.1 })
end)

t.test("under the warning bound passes", function()
	t.assertEqual(verdict(0.24), "pass")
	t.assertEqual(verdict(1.1), "pass")
end)

t.test("between the bounds warns", function()
	t.assertEqual(verdict(1.1001), "warn")
	t.assertEqual(verdict(1.25), "warn")
	t.assertEqual(verdict(1.5), "warn")
end)

t.test("over the limit fails", function()
	t.assertEqual(verdict(1.5001), "fail")
	t.assertEqual(verdict(1.62), "fail")
end)

t.test("a missing reference is not comparable", function()
	for _, case in { { 100, nil }, { nil, 100 }, { 100, 0 }, { 0, 100 }, { 100, "x" }, { 100, 0 / 0 } } do
		t.assertIsNone(ratio_gate.ratio_of(case[1], case[2]))
	end
	t.assertEqual(verdict(nil), "not comparable")
	t.assertEqual(verdict(math.huge), "not comparable")
	t.assertEqual(ratio_gate.ratio_of(150, 100), 1.5)
end)

t.test("looser bounds are refused and tighter ones apply", function()
	for _, config in { { max_ratio = 2 }, { warn_ratio = 1.2 }, { max_ratio = 0 }, { max_ratio = "1.5" }, { max_ratio = 1.2, warn_ratio = 1.3 } } do
		t.assertRaises(function()
			bounds(config)
		end, nil, pylib.dumps(config))
	end
	t.assertEqual(verdict(1.3, { max_ratio = 1.2, warn_ratio = 1.05 }), "fail")
	t.assertEqual(verdict(1.08, { warn_ratio = 1.05 }), "warn")
end)

t.test("gated workloads fail the lane and the rest are only reported", function()
	local ratios = ordered({ { "a", 0.9 }, { "b", 1.2 }, { "c", 1.7 }, { "d", nil }, { "e", 1.7 }, { "f", nil } })
	local result = grade_ratios(ratios, nil, set("a", "b", "c", "d"))
	t.assertEqual(result.passed, { "a" })
	t.assertStartsWith(result.warnings[1], "b:")
	t.assertStartsWith(result.failures[1], "c:")
	t.assertStartsWith(result.failures[2], "d:", "a named criterion with no reference cannot be graded")
	t.assertEqual(#result.failures, 2)
	t.assertStartsWith(result.over_limit[1], "e:")
	t.assertEqual(#result.not_comparable, 2)
	t.assertEqual(result.labels, { a = "pass", b = "warn", c = "over 1.5x", d = "not comparable", e = "over 1.5x", f = "not comparable" })
	t.assertEqual(ratio_gate.problems(result), result.failures)
end)

t.test("without a criterion nothing fails but everything is labelled", function()
	local result = grade_ratios(ordered({ { "a", 1.2 }, { "b", 3.0 }, { "c", nil } }), nil, set())
	t.assertEqual(#ratio_gate.problems(result), 0)
	t.assertEqual(result.labels, { a = "warn", b = "over 1.5x", c = "not comparable" })
end)

t.test("by default every workload is gated", function()
	t.assertEqual(#ratio_gate.problems(grade_ratios(ordered({ { "a", 1.7 }, { "b", nil } }))), 2)
end)

t.test("a warning is an actions annotation only under actions", function()
	local lines = {}
	local result = grade_ratios(ordered({ { "kv", 1.3 }, { "slow", 2.0 } }), nil, set("kv"))
	t.withEnv({ GITHUB_ACTIONS = "true" }, function()
		ratio_gate.announce("platform", result, function(line)
			table.insert(lines, line)
		end)
	end)
	t.assertStartsWith(lines[1], "::warning ")
	t.assertEqual(#lines, 2, "a reported over-limit workload is annotated too")
	lines = {}
	t.withEnv({ GITHUB_ACTIONS = "" }, function()
		ratio_gate.announce("platform", result, function(line)
			table.insert(lines, line)
		end)
	end)
	t.assertStartsWith(lines[1], "warning: platform")
end)

t.run()
