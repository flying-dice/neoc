--!nonstrict
-- Grade the paired lanes' neoc/OpenResty ratios against the criterion (fail above 1.5x, warn above 1.1x).
--
-- Each lane keeps its own self-baseline comparison; this is the second, independent verdict, taken from one paired
-- run and read by every consumer (hosted grading, `bench.luau compare`) through the bounds in ratio_gate.
--
-- Ratios travel as an ordered table {workload = ratio}; a workload with no ratio holds `pylib.null` (Luau tables cannot
-- hold nil), and `pylib.keys` gives the order the Python dict had.

local pylib = require("../../../neoc/benchmarks/lib/pylib")
local ratio_gate = require("../../../neoc/benchmarks/openresty/ratio_gate")

local HERE = pylib.dirname(pylib.resolve((debug.info(1, "s"))))

local ratio_lanes = {}

ratio_lanes.ratio_gate = ratio_gate
ratio_lanes.HERE = HERE

-- The cron metric spans a scheduler wake whose alignment differs by design (a whole UTC second in NeoCloud,
-- a millisecond timer in OpenResty), so it has no like-for-like reference.
local function no_reference(case, metric)
	return case == "cron" and metric == "dispatch_and_commit_ns"
end

--- {case: neoc/OpenResty median paired ratio} from a CLI lane report or one case's summary.
function ratio_lanes.cli_ratios(report)
	local cases
	if report.cases ~= nil then
		cases = report.cases
	else
		cases = pylib.ordered({ [pylib.get(report, "case") or "cli"] = report })
	end
	local ratios = {}
	local order = {}
	for _, name in pylib.keys(cases) do
		local row = cases[name]
		local value = pylib.null
		if row.valid == true then
			value = pylib.get(row, "median_ratio") or pylib.null
		end
		ratios[name] = value
		table.insert(order, name)
	end
	return pylib.ordered(ratios, order)
end

--- {case/metric: median over rounds of neocloud/openresty} from a platform report.
function ratio_lanes.platform_ratios(report)
	local ratios = {}
	local order = {}
	for _, case in pylib.keys(report.cases) do
		local sides = report.cases[case]
		local metrics = {}
		for key in sides.neocloud[1] do
			if sides.openresty[1][key] ~= nil and pylib.endsWith(key, "_ns") then
				table.insert(metrics, key)
			end
		end
		table.sort(metrics)
		for _, metric in metrics do
			local pairs_ = {}
			local missing = false
			for i, a in sides.neocloud do
				local b = sides.openresty[i]
				if b == nil then
					break
				end
				local ratio = ratio_gate.ratio_of(a[metric], b[metric])
				if ratio == nil or ratio == pylib.null then
					missing = true
				else
					table.insert(pairs_, ratio)
				end
			end
			local name = case .. "/" .. metric
			if no_reference(case, metric) or missing or #pairs_ == 0 then
				ratios[name] = pylib.null
			else
				ratios[name] = pylib.median(pairs_)
			end
			table.insert(order, name)
		end
	end
	return pylib.ordered(ratios, order)
end

function ratio_lanes.modules_ratios(report)
	local paired = require("../../../neoc/benchmarks/openresty/paired")
	local ratios = {}
	local order = {}
	for _, name in pylib.keys(report.cases) do
		ratios[name] = paired.metrics(report.cases[name]).paired_cost_ratio
		table.insert(order, name)
	end
	return pylib.ordered(ratios, order)
end

--- The comparisons a story's performance criterion names: the `paired-reference-lane` entries of features.json,
--- followed to the comparisons that list their criterion. The one source of truth for what can fail a lane.
--- Returns a set {name = true}.
function ratio_lanes.gated_comparisons(manifest)
	manifest = manifest or pylib.readJson(HERE .. "/features.json")
	local criteria = {}
	for ref, gap in manifest.gaps do
		if gap.kind == "paired-reference-lane" then
			criteria[ref] = true
		end
	end
	local gated = {}
	for name, comparison in manifest.comparisons do
		for _, ref in comparison.criteria do
			if criteria[ref] then
				gated[name] = true
			end
		end
	end
	return gated
end

--- The features.json comparison a lane's workload belongs to, or nil (module workloads have no comparison).
function ratio_lanes.comparison_of(lane, workload)
	if lane == "cli" then
		return workload
	end
	if lane == "platform" then
		return "platform-" .. pylib.split(workload, "/")[1]
	end
	return nil
end

function ratio_lanes.grade(lane, ratios, manifest)
	local comparisons = ratio_lanes.gated_comparisons(manifest)
	local gated = {}
	for name in ratios do
		local comparison = ratio_lanes.comparison_of(lane, name)
		if comparison ~= nil and comparisons[comparison] then
			gated[name] = true
		end
	end
	local result = ratio_gate.grade_ratios(ratios, nil, gated)
	ratio_gate.announce(lane, result)
	return result
end

return ratio_lanes
