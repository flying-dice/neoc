--!nonstrict
-- scripts/lute.sh run crates/neoc/benchmarks/openresty/test_paired.luau
local pylib = require("../lib/pylib")
local t = require("../lib/unittest")
local paired = require("./paired")

local function evidence(neoc, resty)
	neoc = neoc or 100
	resty = resty or 80
	local pairs_ = pylib.array()
	for n = 0, 6 do
		table.insert(pairs_, { iterations = 10, neoc_ns = neoc, openresty_ns = resty, first = if n % 2 == 0 then "neoc" else "openresty" })
	end
	return {
		schema = 1,
		runner = { profile = "test", arch = "x86_64" },
		control = { runtime = "fixture" },
		rounds = 7,
		errors = {},
		cases = { ["json/read"] = { fixture = "abc", pairs = pairs_ } },
	}
end

t.test("each workload is labelled by its own paired ratio and none fails the lane", function()
	for _, case in { { 100, 100, "passed" }, { 125, 100, "warnings" }, { 160, 100, "over_limit" } } do
		t.assertEqual(#paired.ratio_check(evidence(case[1], case[2]))[case[3]], 1, pylib.dumps(case))
	end
end)

t.test("the self-baseline comparison stays report-only for the ratio", function()
	t.assertEqual(paired.grade(evidence(160, 100), evidence(160, 100)), {})
end)

t.test("same and improved", function()
	t.assertEqual(paired.grade(evidence(), evidence()), {})
	t.assertEqual(paired.grade(evidence(85), evidence()), {})
end)

t.test("absolute and relative cost", function()
	t.assertTrue(#paired.grade(evidence(140, 112), evidence()) > 0)
	t.assertTrue(#paired.grade(evidence(111, 72), evidence()) > 0)
end)

t.test("incompatible or missing", function()
	for _, field in { "cases", "runner", "control" } do
		local other = pylib.deepcopy(evidence())
		other[field] = {}
		t.assertTrue(#paired.grade(other, evidence()) > 0, field)
	end
	local other = evidence()
	other.cases["json/read"].fixture = "different"
	t.assertTrue(#paired.grade(other, evidence()) > 0)
end)

t.test("standalone samples are checked without a paired row", function()
	local report = evidence()
	report.cases = {}
	local samples = pylib.array()
	for _ = 1, report.rounds do
		table.insert(samples, { iterations = 2, neoc_ns = 12 })
	end
	report.neoc_only = { worker = { fixture = "xyz", samples = samples } }
	t.assertEqual(paired.grade(report, report), {})
	local slower = pylib.deepcopy(report)
	for _, sample in slower.neoc_only.worker.samples do
		sample.neoc_ns *= 2
	end
	t.assertTrue(#paired.grade(slower, report) > 0)
	table.remove(slower.neoc_only.worker.samples)
	t.assertTrue(#paired.grade(slower, slower) > 0)
end)

t.test("neither incomplete nor invalid trials can be promoted", function()
	for _, change in { "missing", "zero", "errors", "rounds" } do
		local other = evidence()
		local pairs_ = other.cases["json/read"].pairs
		if change == "missing" then
			table.remove(pairs_)
		elseif change == "zero" then
			pairs_[1].openresty_ns = 0
		elseif change == "errors" then
			other.errors["json/read"] = "invalid result"
		else
			other.rounds = 1
		end
		t.assertTrue(#paired.grade(evidence(), other) > 0, change)
	end
end)

local META = { kind = "native", provider = "OpenResty", api = "ngx.example", source = "https://example.org/api", parity = "matched", limits = "One warm call.", timed = true }

local function meta(patch)
	local m = table.clone(META)
	for k, v in patch or {} do
		m[k] = v
	end
	return m
end

t.test("missing or substitute comparator cannot certify a time", function()
	t.assertRaises(function()
		paired.validate_comparator("example", meta({ kind = "unmatched" }))
	end)
end)

t.test("changed workload or control never inherits an old time", function()
	for _, case in { { "different", true }, { "abc", false } } do
		local status, values = paired.assess(META, evidence().cases["json/read"], case[1], case[2])
		t.assertEqual({ status, values }, { "pending calibration", {} })
	end
end)

t.test("partial feature can time the same user operation", function()
	local status, values = paired.assess(meta({ parity = "partial" }), evidence().cases["json/read"], "abc", true)
	t.assertEqual(status, "neoc slower")
	t.assertEqual(values.paired_cost_ratio, 1.25)
end)

t.test("unqualified fixture has no public ratio", function()
	local status, values = paired.assess(meta({ timed = false }), evidence().cases["json/read"], "abc", true)
	t.assertEqual({ status, values }, { "no comparable timing", {} })
end)

t.run()
