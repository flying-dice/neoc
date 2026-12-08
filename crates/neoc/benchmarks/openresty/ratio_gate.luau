--!nonstrict
-- Grade a paired workload against the OpenResty reference: ratio = neoc time / reference time, from one paired run.
--
-- The product's performance criterion, in one place: a workload warns above WARN_RATIO and, where a story's performance criterion names it, fails above MAX_RATIO
-- (the same semantics as the module kit's `max_ratio` and `warn_ratio`: the bound itself still passes). A comparison
-- may tighten the bounds through its configuration, and a looser value is refused. A workload with no usable
-- reference time is "not comparable": it is listed, never passed as if it had been graded.
--
-- A workload with no ratio holds `pylib.null` (a Luau table cannot hold nil); `grade_ratios` takes the workloads in
-- `pylib.keys` order and `gated` as a set `{name = true}` (nil gates every workload).

local pylib = require("../lib/pylib")

local ratio_gate = {}

ratio_gate.MAX_RATIO = 1.5
ratio_gate.WARN_RATIO = 1.1
local MAX_RATIO, WARN_RATIO = ratio_gate.MAX_RATIO, ratio_gate.WARN_RATIO

local function positive_number(value): boolean
	return type(value) == "number" and pylib.isFinite(value) and value > 0
end

local function describe(value): string
	if type(value) == "string" then
		return "'" .. value .. "'"
	elseif type(value) == "number" then
		return pylib.numberRepr(value)
	end
	return tostring(value)
end

--- The (fail, warn) bounds: the defaults, or tighter ones from `config` ({max_ratio, warn_ratio}).
function ratio_gate.bounds(config)
	config = config or {}
	local fail = config.max_ratio
	if fail == nil then
		fail = MAX_RATIO
	end
	local warn = config.warn_ratio
	if warn == nil then
		warn = WARN_RATIO
	end
	for _, entry in { { "max_ratio", fail }, { "warn_ratio", warn } } do
		if not positive_number(entry[2]) then
			error(`{entry[1]} must be a positive number, got {describe(entry[2])}`, 0)
		end
	end
	if fail > MAX_RATIO or warn > WARN_RATIO then
		error(`refusing looser bounds than the criterion: max_ratio <= {pylib.numberRepr(MAX_RATIO)}, warn_ratio <= {pylib.numberRepr(WARN_RATIO)}`, 0)
	end
	if warn > fail then
		error("warn_ratio must not exceed max_ratio", 0)
	end
	return fail, warn
end

--- neoc time / reference time, or nil when either is missing or not a positive number.
function ratio_gate.ratio_of(neoc, reference)
	if not positive_number(neoc) or not positive_number(reference) then
		return nil
	end
	return neoc / reference
end

--- 'pass', 'warn', 'fail' or 'not comparable' for one workload's ratio.
function ratio_gate.verdict(ratio, config)
	local fail, warn = ratio_gate.bounds(config)
	if ratio == nil or ratio == pylib.null or not positive_number(ratio) then
		return "not comparable"
	end
	if ratio > fail then
		return "fail"
	end
	if ratio > warn then
		return "warn"
	end
	return "pass"
end

--- Grade {workload: ratio or null}: failures, warnings, over-limit (reported only) and not-comparable messages.
---
--- `gated` names the workloads a story's performance criterion asks for: only those can fail the lane (over the
--- limit, or with no reference to grade). Every other workload is computed and labelled, and one over the limit is
--- reported in `over_limit` like a warning. `nil` gates every workload.
function ratio_gate.grade_ratios(ratios, config, gated)
	local fail, warn = ratio_gate.bounds(config)
	local result = pylib.ordered({
		max_ratio = pylib.float(fail),
		warn_ratio = pylib.float(warn),
		failures = pylib.array({}),
		warnings = pylib.array({}),
		over_limit = pylib.array({}),
		not_comparable = pylib.array({}),
		passed = pylib.array({}),
		labels = {},
		gated = pylib.array({}),
	}, { "max_ratio", "warn_ratio", "failures", "warnings", "over_limit", "not_comparable", "passed", "labels", "gated" })
	local label_order = {}
	local fail_text = pylib.floatRepr(fail)
	local warn_text = pylib.floatRepr(warn)
	for _, name in pylib.keys(ratios) do
		local ratio = ratios[name]
		local status = ratio_gate.verdict(ratio, config)
		local is_gated = gated == nil or gated[name] == true
		if is_gated then
			table.insert(result.gated, name)
		end
		local labels = { pass = "pass", warn = "warn", fail = `over {fail_text}x`, ["not comparable"] = "not comparable" }
		result.labels[name] = labels[status]
		table.insert(label_order, name)
		if status == "fail" then
			local line = `{name}: neoc is {pylib.fixed(ratio, 2)}x the OpenResty reference, over the {fail_text}x limit`
			if is_gated then
				table.insert(result.failures, line)
			else
				table.insert(result.over_limit, line .. " (reported: no criterion gates it)")
			end
		elseif status == "warn" then
			table.insert(
				result.warnings,
				`{name}: neoc is {pylib.fixed(ratio, 2)}x the OpenResty reference, over {warn_text}x (fails above {fail_text}x)`
			)
		elseif status == "pass" then
			table.insert(result.passed, name)
		else
			local line = `{name}: no reference time to compare with`
			table.insert(result.not_comparable, line)
			if is_gated then
				table.insert(result.failures, `{name}: a criterion asks for it but there is no reference time to grade`)
			end
		end
	end
	pylib.ordered(result.labels, label_order)
	return result
end

--- What stops a lane: a criterion-named workload over the limit or not gradable.
function ratio_gate.problems(result)
	return pylib.array(table.clone(result.failures))
end

--- Print the verdicts; a warning is also a `::warning` annotation under GitHub Actions.
function ratio_gate.announce(lane, result, out)
	out = out or print
	local actions = pylib.env("GITHUB_ACTIONS") == "true"
	local lines = {}
	for _, line in result.warnings do
		table.insert(lines, line)
	end
	for _, line in result.over_limit do
		table.insert(lines, line)
	end
	for _, line in lines do
		out(if actions then `::warning title=OpenResty ratio ({lane})::{line}` else `warning: {lane}: {line}`)
	end
	for _, line in result.not_comparable do
		out(`not comparable: {lane}: {line}`)
	end
end

return ratio_gate
