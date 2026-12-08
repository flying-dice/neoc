--!nonstrict
-- The platform gate's grading of paired trials: which workloads and timings a report must hold, and how a candidate
-- compares with a reference. The trials themselves are collected by measure.py, which runs inside the benchmark's
-- client container (an image with Python and no Lute: compose.yaml's `measure` service); this is the same grading
-- for the hosts that read the reports (grade_hosted.luau, the ratio lanes), so keep the two in step.

local pylib = require("../../../../neoc/benchmarks/lib/pylib")

local measure = {}

measure.SIDES = { "neocloud", "openresty" }
measure.CASES = { "env", "node", "kv", "queue", "cron" }
measure.METRICS = {
	env = { "response_ns" },
	node = { "response_ns" },
	kv = { "get_ns", "put_ns" },
	queue = { "delivery_observed_ns", "enqueue_ns" },
	cron = { "dispatch_and_commit_ns" },
}
measure.SAMPLES_PER_TRIAL = { env = 11, node = 11, kv = 7, queue = 3, cron = 1 }
-- Queue observation includes a half-second poll phase. Cron dispatch is aligned
-- on a whole UTC second in NeoCloud and on a millisecond timer in OpenResty.
measure.FLOOR_NS = { delivery_observed_ns = 250000000, dispatch_and_commit_ns = 300000000 }

local METRICS = measure.METRICS

local function is_count(value): boolean
	return type(value) == "number" and pylib.isInt(value) and value >= 0
end

local function median_of(items, key): number
	local values = {}
	for _, item in items do
		table.insert(values, item[key])
	end
	return pylib.median(values)
end

function measure.valid_report(report): boolean
	local cases = report.cases
	if next(report.errors) ~= nil then
		return false
	end
	if next(cases) == nil then
		return false
	end
	local selected = {}
	for _, name in report.selection do
		selected[name] = true
	end
	for name in cases do
		if not selected[name] then
			return false
		end
	end
	for name in selected do
		if cases[name] == nil then
			return false
		end
	end
	for case, sides in cases do
		local count = 0
		for side in sides do
			count += 1
			if not table.find(measure.SIDES, side) then
				return false
			end
		end
		if count ~= #measure.SIDES then
			return false
		end
		for _, measurements in sides do
			if #measurements ~= report.rounds then
				return false
			end
			for _, row in measurements do
				local metrics = METRICS[case]
				for _, key in metrics do
					if row[key] == nil or not is_count(row[key]) then
						return false
					end
				end
				if case ~= "cron" then
					local operations = row.operations or {}
					if #operations ~= measure.SAMPLES_PER_TRIAL[case] then
						return false
					end
					for _, item in operations do
						local n = 0
						for key, value in item do
							n += 1
							if not table.find(metrics, key) or not is_count(value) then
								return false
							end
						end
						if n ~= #metrics then
							return false
						end
					end
					for _, key in metrics do
						if row[key] ~= median_of(operations, key) then
							return false
						end
					end
				end
			end
		end
	end
	return true
end

function measure.medians(cases)
	local result = {}
	local order = {}
	for _, case in pylib.keys(cases) do
		local sides = {}
		local side_order = {}
		for _, side in pylib.keys(cases[case]) do
			local keys = table.clone(METRICS[case])
			table.sort(keys)
			local metrics = {}
			for _, key in keys do
				metrics[key] = median_of(cases[case][side], key)
			end
			sides[side] = pylib.ordered(metrics, keys)
			table.insert(side_order, side)
		end
		result[case] = pylib.ordered(sides, side_order)
		table.insert(order, case)
	end
	return pylib.ordered(result, order)
end

function measure.grade(previous, current, tolerance)
	if not (measure.valid_report(previous) and measure.valid_report(current)) then
		return pylib.array({ "Incomplete or failed platform samples" })
	end
	for _, key in { "schema", "environment", "rounds", "selection" } do
		if not pylib.equal(previous[key], current[key]) then
			return pylib.array({ "Platform baseline requires the same fixture, runner, rounds and case selection" })
		end
	end
	if current.rounds < 3 then
		return pylib.array({ "Grading requires at least three paired trials" })
	end
	local problems = pylib.array({})
	local before = measure.medians(previous.cases)
	local after = measure.medians(current.cases)
	for _, case in pylib.keys(after) do
		for _, side in pylib.keys(after[case]) do
			local metrics = after[case][side]
			for _, key in pylib.keys(metrics) do
				local value = metrics[key]
				local old = before[case][side][key]
				local change = if side == "neocloud" then value - old else math.abs(value - old)
				if change > old * tolerance + (measure.FLOOR_NS[key] or 1000000) then
					table.insert(problems, `{case}/{side}/{key}: {pylib.fixed(old / 1e6, 3)} ms became {pylib.fixed(value / 1e6, 3)} ms`)
				end
			end
		end
	end
	return problems
end

return measure
