--!nonstrict
-- Summarize repeat trials and optionally compare NeoCloud against a saved baseline.
--
--   scripts/lute.sh run report.luau RESULTS [--baseline FILE] [--tolerance 0.15] [--dynamo-p99-tolerance 0.30]
--       [--snapshot FILE] [--runner NAME] [--expected-rounds N] [--expected-mode rate|concurrency]
--       [--verdict FILE] [--same-runner]

local pylib = require("../../../neoc/benchmarks/lib/pylib")

local report = {}

local LATENCY_NOISE_MS = 0.1

local function exitWith(message)
	error({ systemExit = message }, 0)
end

local function isNull(v): boolean
	return pylib.isNull(v)
end

function report.read_samples(path: string)
	if pylib.isFile(path) then
		return pylib.readJson(path).samples
	end
	local files = {}
	for _, name in pylib.glob(path, "*-rate-*.json") do
		table.insert(files, pylib.join(path, name))
	end
	for _, name in pylib.glob(path, "*-concurrency-*.json") do
		table.insert(files, pylib.join(path, name))
	end
	table.sort(files)
	local samples = {}
	for _, file in files do
		table.insert(samples, pylib.readJson(file))
	end
	return samples
end

--- Python's tuple ordering for the (runtime, mode, signature) keys.
local function compareValues(a, b): number
	if isNull(a) or isNull(b) then
		return 0
	end
	if a < b then
		return -1
	elseif a > b then
		return 1
	end
	return 0
end

local function compareKeys(a, b): number
	local c = compareValues(a.runtime, b.runtime)
	if c ~= 0 then
		return c
	end
	c = compareValues(a.mode, b.mode)
	if c ~= 0 then
		return c
	end
	for i = 1, math.max(#a.signature, #b.signature) do
		if a.signature[i] == nil then
			return -1
		elseif b.signature[i] == nil then
			return 1
		end
		c = compareValues(a.signature[i], b.signature[i])
		if c ~= 0 then
			return c
		end
	end
	return 0
end

local function sortedGroups(groups)
	table.sort(groups, function(a, b)
		return compareKeys(a, b) < 0
	end)
	return groups
end

function report.measured_routes(trial)
	local routes = {}
	for case, latency in trial.per_case do
		if not isNull(latency) then
			routes[case] = true
		end
	end
	return routes
end

local function sameSet(a, b): boolean
	for k in a do
		if not b[k] then
			return false
		end
	end
	for k in b do
		if not a[k] then
			return false
		end
	end
	return true
end

--- A grouping: { list = {{runtime, mode, signature, key, trials}}, byKey = {[runtime|mode|json]: group} }.
function report.group(samples, path: string)
	local list, byKey = {}, {}
	for _, sample in samples do
		if isNull(sample.latency) then
			exitWith(`Incomplete {sample.runtime} {sample.mode} trial in {path}`)
		end
		local signature = { sample.workload, sample.duration, sample.vus, sample.rate }
		table.insert(signature, pylib.get(sample, "http_concurrency") or 1)
		if sample.workload == "mixed" or sample.workload == "projection" then
			table.insert(signature, pylib.get(sample, "neo_json_mode") or "select")
			table.insert(signature, pylib.get(sample, "openresty_json_mode") or "full")
		end
		local key = `{sample.runtime}|{sample.mode}|{pylib.dumps(signature)}`
		local group = byKey[key]
		if not group then
			group = { runtime = sample.runtime, mode = sample.mode, signature = signature, key = key, trials = {} }
			byKey[key] = group
			table.insert(list, group)
		end
		table.insert(group.trials, sample)
	end
	if #list == 0 then
		exitWith(`No benchmark samples in {path}`)
	end
	for _, group in list do
		local routes = report.measured_routes(group.trials[1])
		for _, trial in group.trials do
			if not sameSet(report.measured_routes(trial), routes) then
				exitWith(`Inconsistent route coverage in {group.runtime} {group.mode} trials in {path}`)
			end
		end
	end
	return { list = sortedGroups(list), byKey = byKey }
end

--- The overall latency, then each measured case, as { {case, latency...} } in the first trial's order.
local function lines(samples)
	local result = { { "overall", (function()
		local all = {}
		for _, trial in samples do
			table.insert(all, trial.latency)
		end
		return all
	end)() } }
	local first = samples[1].per_case
	for _, case in pylib.keys(first) do
		if not isNull(first[case]) then
			local trends = {}
			for _, trial in samples do
				table.insert(trends, trial.per_case[case])
			end
			table.insert(result, { case, trends })
		end
	end
	return result
end

--- {order = {case...}, [case] = {p50, p95, p99}} (Python's dict of (med, p(95), p(99)) tuples).
function report.summarize(samples)
	local result = { order = {} }
	for _, entry in lines(samples) do
		local case, trends = entry[1], entry[2]
		local row = {}
		for i, key in { "med", "p(95)", "p(99)" } do
			local values = {}
			for _, trend in trends do
				table.insert(values, trend[key])
			end
			row[i] = pylib.median(values)
		end
		result[case] = row
		table.insert(result.order, case)
	end
	return result
end

local function keysOf(summary)
	local keys = {}
	for _, case in summary.order do
		keys[case] = true
	end
	return keys
end

function report.delta(current: number, previous: number?): string
	if previous and previous ~= 0 then
		return pylib.signedPercent(current / previous - 1, 1)
	end
	return "n/a"
end

function report.latency_margin(reference: number, tolerance: number): number
	return math.max(reference * tolerance, LATENCY_NOISE_MS)
end

function report.throughput(trials): number
	local values = {}
	for _, trial in trials do
		table.insert(values, trial.successful_rps)
	end
	return pylib.median(values)
end

function report.provenance(path: string)
	if pylib.isFile(path) then
		local value = pylib.get(pylib.readJson(path), "provenance")
		return value or {}
	end
	local result = {}
	for _, name in { "provenance.txt", "runner.txt" } do
		local file = pylib.join(path, name)
		if pylib.isFile(file) then
			for _, line in pylib.splitlines(pylib.read(file)) do
				table.insert(result, line)
			end
		end
	end
	return result
end

function report.provenance_field(list, prefix: string): string
	for _, line in list do
		if pylib.startsWith(line, prefix) then
			return pylib.strip(string.sub(line, #prefix + 1))
		end
	end
	return ""
end

local function append(list, value)
	table.insert(list, value)
end

function report.write_verdict(path, current_details, baseline_details, errors, regressions, control_drift, same_runner)
	local current_cpu = report.provenance_field(current_details, "Model name:")
	local reference_cpu = report.provenance_field(baseline_details, "Model name:")
	if current_cpu ~= "" and reference_cpu ~= "" and current_cpu ~= reference_cpu then
		append(control_drift, `runner CPU model changed from {reference_cpu} to {current_cpu}`)
		print(control_drift[#control_drift])
	end
	if same_runner then
		for _, prefix in { "GitHub Actions run ", "OpenResty image ID ", "cpuset worker=" } do
			local actual = report.provenance_field(current_details, prefix)
			local previous = report.provenance_field(baseline_details, prefix)
			if actual == "" or actual ~= previous then
				append(errors, `same-runner control mismatch for {pylib.strip(prefix)}`)
			end
		end
		local function images(details)
			local set, count = {}, 0
			for _, line in details do
				if string.find(line, "@sha256:", 1, true) then
					set[line] = true
					count += 1
				end
			end
			return set, count
		end
		local currentImages, currentCount = images(current_details)
		local baselineImages = images(baseline_details)
		if currentCount == 0 or not sameSet(currentImages, baselineImages) then
			append(errors, "same-runner control mismatch for pinned backing and load images")
		end
	end
	local status
	if #errors > 0 then
		status = "invalid-evidence"
	elseif #control_drift > 0 then
		status = if same_runner then "unresolved-control-drift" else "replay-required"
	elseif #regressions > 0 then
		status = if same_runner then "validated-candidate-slowdown" else "candidate-slowdown"
	else
		status = if same_runner then "passed-same-runner" else "passed"
	end
	local reference_source = report.provenance_field(baseline_details, "NeoCloud image source revision ")
	if reference_source == "" then
		reference_source = report.provenance_field(baseline_details, "source revision ")
	end
	local verdict = pylib.ordered({
		status = status,
		evidence_errors = pylib.array(errors),
		performance_regressions = pylib.array(regressions),
		control_drift = pylib.array(control_drift),
		reference_source = reference_source,
	}, { "status", "evidence_errors", "performance_regressions", "control_drift", "reference_source" })
	pylib.write(path, pylib.dumps(verdict, { indent = 2 }) .. "\n")
	print(`\nCheck outcome: {status}`)
	return status
end

function report.compare_relative(mode: string, signature, current, baseline, args)
	local suffix = pylib.dumps(signature)
	local controlKey = `openresty|{mode}|{suffix}`
	local neoKey = `neocloud|{mode}|{suffix}`
	local control = current.byKey[controlKey].trials
	local old_control = baseline.byKey[controlKey].trials
	local candidate = current.byKey[neoKey].trials
	local base = baseline.byKey[neoKey].trials
	local errors = {}
	print(`\n{mode} {signature[1]} NeoCloud/OpenResty relative to baseline`)
	if mode == "concurrency" then
		local control_rps = report.throughput(control)
		local old_control_rps = report.throughput(old_control)
		if control_rps == 0 or old_control_rps == 0 then
			return { "concurrency: OpenResty control has no successful throughput" }
		end
		local candidate_ratio = report.throughput(candidate) / control_rps
		local base_ratio = report.throughput(base) / old_control_rps
		print(`  {report.delta(candidate_ratio, base_ratio)} throughput ratio`)
		if candidate_ratio < base_ratio * (1 - args.tolerance) then
			append(errors, "concurrency: throughput relative to OpenResty fell below tolerance")
		end
		return errors
	end

	local current_latency, baseline_latency = report.summarize(candidate), report.summarize(base)
	local control_latency, old_control_latency = report.summarize(control), report.summarize(old_control)
	for _, case in current_latency.order do
		local p95, p99 = current_latency[case][2], current_latency[case][3]
		if control_latency[case] == nil or old_control_latency[case] == nil then
			append(errors, `rate: OpenResty control is missing {case}`)
			continue
		end
		local previous_p95, previous_p99 = baseline_latency[case][2], baseline_latency[case][3]
		local control_p95, control_p99 = control_latency[case][2], control_latency[case][3]
		local old_p95, old_p99 = old_control_latency[case][2], old_control_latency[case][3]
		if old_p95 ~= 0 and control_p95 ~= 0 then
			local expected = previous_p95 * control_p95 / old_p95
			print(string.format("  %-10s %8s p95 ratio", case, report.delta(p95, expected)))
			if p95 > expected + report.latency_margin(expected, args.tolerance) then
				append(errors, `rate: {case} p95 relative to OpenResty exceeded tolerance`)
			end
		end
		if case == "dynamo" and args.dynamo_p99_tolerance ~= nil and old_p99 ~= 0 and control_p99 ~= 0 then
			local expected = previous_p99 * control_p99 / old_p99
			print(string.format("  %-10s %8s p99 ratio", case, report.delta(p99, expected)))
			if p99 > expected + report.latency_margin(expected, args.dynamo_p99_tolerance) then
				append(errors, "rate: dynamo p99 relative to OpenResty exceeded tolerance")
			end
		end
	end
	return errors
end

local SPECS = {
	{ name = "results" },
	{ name = "--baseline" },
	{ name = "--tolerance", kind = "float" },
	{ name = "--dynamo-p99-tolerance", kind = "float" },
	{ name = "--snapshot" },
	{ name = "--runner" },
	{ name = "--expected-rounds", kind = "int" },
	{ name = "--expected-mode", kind = "append", choices = { "rate", "concurrency" } },
	{ name = "--verdict" },
	{ name = "--same-runner", kind = "flag" },
}

local function sortedStrings(set)
	local list = {}
	for k in set do
		table.insert(list, k)
	end
	table.sort(list)
	return list
end

local function dedupe(list)
	local seen, out = {}, {}
	for _, v in list do
		if not seen[v] then
			seen[v] = true
			table.insert(out, v)
		end
	end
	return out
end

local function listRepr(list): string
	local parts = {}
	for _, v in list do
		table.insert(parts, "'" .. v .. "'")
	end
	return "[" .. table.concat(parts, ", ") .. "]"
end

function report.main(argv: { string }): number
	local args = pylib.parseArgs(argv, SPECS)
	if args.baseline and (args.tolerance == nil or not (0 <= args.tolerance and args.tolerance < 1)) then
		error({ usage = "--baseline requires --tolerance between 0 and 1" })
	end
	if args.dynamo_p99_tolerance ~= nil and not (0 <= args.dynamo_p99_tolerance and args.dynamo_p99_tolerance < 1) then
		error({ usage = "--dynamo-p99-tolerance must be between 0 and 1" })
	end
	if args.same_runner and (not args.baseline or not args.verdict) then
		error({ usage = "--same-runner requires --baseline and --verdict" })
	end
	local samples = report.read_samples(args.results)
	local current = report.group(samples, args.results)
	local current_details = report.provenance(args.results)
	if args.snapshot then
		local snapshot = pylib.ordered({
			runner = args.runner or pylib.null,
			samples = samples,
			provenance = pylib.array(current_details),
		}, { "runner", "samples", "provenance" })
		pylib.write(args.snapshot, pylib.dumps(snapshot, { indent = 2 }) .. "\n")
	end
	local baseline = { list = {}, byKey = {} }
	local baseline_details = {}
	if args.baseline then
		if args.runner then
			local ok = pylib.isFile(args.baseline)
			if ok then
				ok = pylib.get(pylib.readJson(args.baseline), "runner") == args.runner
			end
			if not ok then
				exitWith("Baseline does not match this runner or hosted profile. Run calibration on it first.")
			end
		end
		baseline = report.group(report.read_samples(args.baseline), args.baseline)
		baseline_details = report.provenance(args.baseline)
	end
	local errors = {}
	for _, group in baseline.list do
		if current.byKey[group.key] == nil then
			append(errors, `{group.runtime} {group.mode}: missing trial group with matching workload parameters`)
		end
	end
	local regressions = {}
	local control_drift = {}
	if args.expected_rounds ~= nil then
		local expected, observed = {}, {}
		for _, runtime in { "neocloud", "openresty" } do
			for _, mode in args.expected_mode do
				expected[`{runtime} {mode}`] = { runtime, mode }
			end
		end
		for _, group in current.list do
			observed[`{group.runtime} {group.mode}`] = true
		end
		local missing = {}
		for key in expected do
			if not observed[key] then
				table.insert(missing, key)
			end
		end
		table.sort(missing)
		for _, key in missing do
			append(errors, `{key}: missing trial group`)
		end
		for _, group in current.list do
			if #group.trials ~= args.expected_rounds then
				append(errors, `{group.runtime} {group.mode}: expected {args.expected_rounds} trials, found {#group.trials}`)
			end
		end
	end
	local matching = {}
	for _, group in current.list do
		local runtime, mode, signature, trials = group.runtime, group.mode, group.signature, group.trials
		local received = report.throughput(trials)
		local dropped, invalid = 0, 0
		for _, t in trials do
			dropped += t.dropped
			invalid += t.invalid
		end
		print(
			`\n{runtime} {mode} {signature[1]} | {#trials} trials | {pylib.fixed(received, 1)} valid rps`
				.. ` | {pylib.numberRepr(invalid)} invalid | {pylib.numberRepr(dropped)} dropped`
		)
		local details = report.summarize(trials)
		for _, case in details.order do
			local row = details[case]
			print(string.format("  %-10s %8.3f p50  %8.3f p95  %8.3f p99 ms", case, row[1], row[2], row[3]))
		end
		if invalid ~= 0 or (mode == "rate" and dropped ~= 0) then
			append(errors, `{runtime} {mode}: invalid responses or dropped arrivals`)
		end
		if not args.baseline then
			continue
		end
		local baseGroup = baseline.byKey[group.key]
		if baseGroup == nil then
			append(errors, `{runtime} {mode}: no baseline with matching workload parameters`)
			continue
		end
		local base = baseGroup.trials
		if #trials ~= #base then
			append(errors, `{runtime} {mode}: expected {#base} trials, found {#trials}`)
		end
		local reference = report.summarize(base)
		local detailKeys, referenceKeys = keysOf(details), keysOf(reference)
		if not sameSet(detailKeys, referenceKeys) then
			local missing, extra = {}, {}
			for k in referenceKeys do
				if not detailKeys[k] then
					table.insert(missing, k)
				end
			end
			for k in detailKeys do
				if not referenceKeys[k] then
					table.insert(extra, k)
				end
			end
			table.sort(missing)
			table.sort(extra)
			append(errors, `{runtime} {mode}: route coverage differs, missing {listRepr(missing)}, extra {listRepr(extra)}`)
		elseif #trials == #base then
			matching[group.key] = group
		end
		local previous_rps = report.throughput(base)
		for _, t in base do
			if t.invalid ~= 0 or (mode == "rate" and t.dropped ~= 0) then
				append(errors, `{runtime} {mode}: invalid responses or dropped arrivals in the baseline`)
				break
			end
		end
		print(`  vs baseline {report.delta(received, previous_rps)} req/s`)
		if runtime == "openresty" and mode == "concurrency" and math.abs(received - previous_rps) > previous_rps * args.tolerance then
			append(control_drift, `OpenResty throughput drift exceeded tolerance ({report.delta(received, previous_rps)})`)
		end
		for _, case in details.order do
			if reference[case] == nil then
				continue
			end
			local p95, p99 = details[case][2], details[case][3]
			local baseline_p95, baseline_p99 = reference[case][2], reference[case][3]
			print(string.format("  %-10s %8s p95  %8s p99", case, report.delta(p95, baseline_p95), report.delta(p99, baseline_p99)))
			if runtime == "openresty" and mode == "rate" and math.abs(p95 - baseline_p95) > report.latency_margin(baseline_p95, args.tolerance) then
				append(control_drift, `OpenResty {case} p95 drift exceeded tolerance ({report.delta(p95, baseline_p95)})`)
			end
			if
				runtime == "openresty"
				and mode == "rate"
				and case == "dynamo"
				and args.dynamo_p99_tolerance ~= nil
				and math.abs(p99 - baseline_p99) > report.latency_margin(baseline_p99, args.dynamo_p99_tolerance)
			then
				append(control_drift, `OpenResty dynamo p99 drift exceeded tolerance ({report.delta(p99, baseline_p99)})`)
			end
			if runtime == "neocloud" and mode == "rate" then
				if p95 > baseline_p95 + report.latency_margin(baseline_p95, args.tolerance) then
					append(regressions, `rate: {case} p95 exceeded tolerance`)
				end
				if
					case == "dynamo"
					and args.dynamo_p99_tolerance ~= nil
					and p99 > baseline_p99 + report.latency_margin(baseline_p99, args.dynamo_p99_tolerance)
				then
					append(regressions, "rate: dynamo p99 exceeded tolerance")
				end
			end
		end
		if runtime == "neocloud" and mode == "concurrency" and received < previous_rps * (1 - args.tolerance) then
			append(regressions, "concurrency: successful throughput fell below tolerance")
		end
	end

	for _, group in current.list do
		if matching[group.key] and group.runtime == "neocloud" then
			local controlKey = `openresty|{group.mode}|{pylib.dumps(group.signature)}`
			if matching[controlKey] then
				for _, line in report.compare_relative(group.mode, group.signature, current, baseline, args) do
					append(regressions, line)
				end
			end
		end
	end

	for _, change in control_drift do
		print(change)
	end
	local verdict = nil
	if args.verdict then
		verdict = report.write_verdict(args.verdict, current_details, baseline_details, errors, regressions, control_drift, args.same_runner)
	end
	if #errors > 0 or #regressions > 0 then
		local all = table.clone(errors)
		for _, line in regressions do
			table.insert(all, line)
		end
		exitWith("\n" .. table.concat(dedupe(all), "\n"))
	end
	if verdict == "replay-required" or verdict == "unresolved-control-drift" then
		exitWith(1)
	end
	return 0
end

if pylib.isMain("report.luau") then
	pylib.exit(report.main)
end

return report
