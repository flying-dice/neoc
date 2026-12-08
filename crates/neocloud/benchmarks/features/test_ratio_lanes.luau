--!nonstrict
-- scripts/lute.sh run crates/neocloud/benchmarks/features/test_ratio_lanes.luau
local pylib = require("../../../neoc/benchmarks/lib/pylib")
local t = require("../../../neoc/benchmarks/lib/unittest")
local ratio_lanes = require("./ratio_lanes")
local ratio_gate = ratio_lanes.ratio_gate

local function cli_case(ratio, valid)
	if valid == nil then
		valid = true
	end
	return { valid = valid, median_ratio = if ratio == nil then pylib.null else ratio }
end

local MANIFEST = {
	gaps = { ["neoc/008/11"] = { kind = "paired-reference-lane" }, ["neoc/1/1"] = { kind = "documentation" } },
	comparisons = {
		["cli-require"] = { criteria = { "neoc/008/11" } },
		["cli-args"] = { criteria = { "neoc/1/1" } },
		["platform-kv"] = { criteria = { "neoc/008/11" } },
	},
}

local function names(lines)
	local out = {}
	for _, line in lines do
		table.insert(out, pylib.split(line, ":")[1])
	end
	table.sort(out)
	return out
end

t.test("the gated set comes from the criteria the inventory ties to a comparison", function()
	t.assertEqual(ratio_lanes.gated_comparisons(MANIFEST), { ["cli-require"] = true, ["platform-kv"] = true })
	t.assertTrue(ratio_lanes.gated_comparisons()["platform-kv"])
end)

t.test("only criterion workloads can fail and the rest are reported", function()
	local result = ratio_lanes.grade(
		"cli",
		ratio_lanes.cli_ratios({
			cases = {
				["cli-inline"] = cli_case(0.24),
				["cli-args"] = cli_case(1.8),
				["cli-require"] = cli_case(1.8),
				["cli-error"] = cli_case(nil, false),
			},
		}),
		MANIFEST
	)
	t.assertEqual(names(result.failures), { "cli-require" })
	t.assertEqual(names(result.over_limit), { "cli-args" })
	t.assertEqual(result.labels["cli-args"], "over 1.5x")
	t.assertEqual(result.labels["cli-error"], "not comparable")
	local ok = ratio_lanes.grade("cli", { ["cli-require"] = 1.3, ["cli-args"] = 2.0 }, MANIFEST)
	t.assertEqual({ #ok.failures, #ok.warnings, #ok.over_limit }, { 0, 1, 1 })
end)

t.test("module workloads have no criterion so none can fail", function()
	local result = ratio_lanes.grade("modules", pylib.ordered({ ["json/encode"] = 4.0, ["x/y"] = pylib.null }, { "json/encode", "x/y" }), MANIFEST)
	t.assertEqual(#ratio_gate.problems(result), 0)
	t.assertEqual(result.labels["json/encode"], "over 1.5x")
end)

t.test("one case summary is graded under its name", function()
	local ratios = ratio_lanes.cli_ratios({ cases = { ["cli-require"] = cli_case(1.0) } })
	t.assertEqual(ratios, { ["cli-require"] = 1.0 })
end)

t.test("platform metrics use the median round ratio and skip the unaligned cron", function()
	local function rounds(put, get)
		return { { put_ns = put, get_ns = get }, { put_ns = put, get_ns = get }, { put_ns = put, get_ns = get } }
	end
	local ratios = ratio_lanes.platform_ratios({
		cases = {
			kv = { neocloud = rounds(160, 100), openresty = rounds(100, 100) },
			cron = {
				neocloud = { { dispatch_and_commit_ns = 5 }, { dispatch_and_commit_ns = 5 }, { dispatch_and_commit_ns = 5 } },
				openresty = { { dispatch_and_commit_ns = 1 }, { dispatch_and_commit_ns = 1 }, { dispatch_and_commit_ns = 1 } },
			},
		},
	})
	t.assertEqual(ratios, {
		["kv/get_ns"] = 1.0,
		["kv/put_ns"] = 1.6,
		["cron/dispatch_and_commit_ns"] = pylib.null,
	})
end)

t.run()
