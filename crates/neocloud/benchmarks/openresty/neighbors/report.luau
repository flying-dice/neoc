--!nonstrict
-- Compare matched ten-app trials and show per-app interference.
--
--   scripts/lute.sh run report.luau RESULTS

local pylib = require("../../../../neoc/benchmarks/lib/pylib")

local report = {}

report.RUNTIMES = { "neocloud", "openresty" }
report.NAMES = { neocloud = "NeoCloud", openresty = "OpenResty" }
report.PROFILES = { "clean", "noisy" }
report.APPS = {}
for i = 1, 10 do
	table.insert(report.APPS, string.format("tenant%02d", i))
end

local function exitWith(message)
	error({ systemExit = message }, 0)
end

local function groupKey(runtime: string, profile: string): string
	return `{runtime}|{profile}`
end
report.groupKey = groupKey

--- {["runtime|profile"] = {trial...}} from a snapshot file or a folder of trial files.
function report.read_trials(path: string)
	local trials
	if pylib.isFile(path) then
		trials = pylib.readJson(path).trials
	else
		trials = {}
		for _, name in pylib.glob(path, "*.json") do
			table.insert(trials, pylib.readJson(pylib.join(path, name)))
		end
	end
	local complete = #trials > 0
	for _, trial in trials do
		if pylib.isNull(trial.neighbours.latency) then
			complete = false
		end
	end
	if not complete then
		exitWith("Expected complete trials with foreground neighbour samples")
	end
	local groups = {}
	for _, runtime in report.RUNTIMES do
		for _, profile in report.PROFILES do
			local batch = {}
			for _, trial in trials do
				if trial.runtime == runtime and trial.profile == profile then
					table.insert(batch, trial)
				end
			end
			groups[groupKey(runtime, profile)] = batch
		end
	end
	local signatures = {}
	for _, runtime in report.RUNTIMES do
		for _, profile in report.PROFILES do
			local rows = {}
			for _, t in groups[groupKey(runtime, profile)] do
				table.insert(rows, pylib.dumps({
					t.seed, t.rate, t.seconds, t.foreground_vus,
					pylib.get(t, "noise_operation") or "cpu", pylib.get(t, "openresty_topology") or "shared",
				}))
			end
			table.sort(rows)
			table.insert(signatures, rows)
		end
	end
	local bad = #signatures[1] == 0
	for _, sig in signatures do
		if not pylib.equal(pylib.array(sig), pylib.array(signatures[1])) then
			bad = true
		end
	end
	if bad then
		exitWith("Expected matched traffic settings for both profiles and runtimes")
	end
	local noise, count = {}, 0
	for _, trial in trials do
		if trial.profile == "noisy" and not noise[trial.noise_vus] then
			noise[trial.noise_vus] = true
			count += 1
		end
	end
	if count ~= 1 then
		exitWith("Expected the same noisy client count for all noisy trials")
	end
	return groups
end

function report.rps(batch, field: string): number
	local values = {}
	for _, t in batch do
		table.insert(values, (t[field].total - t[field].errors) / t.seconds)
	end
	return pylib.median(values)
end

function report.latency(batch, scope, metric: string): number
	local values = {}
	for _, t in batch do
		table.insert(values, scope(t).latency[metric])
	end
	return pylib.median(values)
end

local function sumOf(batch, pick): number
	local total = 0
	for _, t in batch do
		total += pick(t)
	end
	return total
end

function report.print_report(groups)
	local settings = groups[groupKey("neocloud", "noisy")][1]
	local operation = ({ cpu = "CPU", io = "HTTP I/O" })[pylib.get(settings, "noise_operation") or "cpu"]
	print("# Ten apps and one noisy neighbour\n")
	print(`OpenResty topology: {pylib.get(settings, "openresty_topology") or "shared"}.\n`)
	print(
		`{#groups[groupKey("neocloud", "clean")]} matched {pylib.numberRepr(settings.seconds)} s trials per profile. `
			.. `{pylib.numberRepr(settings.rate)} foreground requests/s. The noisy profile adds `
			.. `{pylib.numberRepr(settings.noise_vus)} continuous {operation} clients to tenant10.\n`
	)
	print(
		"| Runtime | Profile | Valid foreground req/s | Foreground errors | Dropped arrivals |"
			.. " Nine-app p50 | Nine-app p95 | Nine-app p99 | Noisy req/s | Noisy p95 | Noisy errors |"
	)
	print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
	for _, runtime in report.RUNTIMES do
		for _, profile in report.PROFILES do
			local batch = groups[groupKey(runtime, profile)]
			local foreground_errors = sumOf(batch, function(t) return t.foreground.errors end)
			local noise_errors = sumOf(batch, function(t) return t.noise.errors end)
			local dropped = sumOf(batch, function(t) return t.dropped end)
			local function neighbours(t) return t.neighbours end
			local p50 = report.latency(batch, neighbours, "med")
			local p95 = report.latency(batch, neighbours, "p(95)")
			local p99 = report.latency(batch, neighbours, "p(99)")
			local noise_p95 = "—"
			if profile == "noisy" then
				noise_p95 = pylib.fixed(report.latency(batch, function(t) return t.noise end, "p(95)"), 3) .. " ms"
			end
			print(
				`| {report.NAMES[runtime]} | {profile} | {pylib.fixed(report.rps(batch, "foreground"), 0)} | {pylib.numberRepr(foreground_errors)} | `
					.. `{pylib.numberRepr(dropped)} | {pylib.fixed(p50, 3)} ms | {pylib.fixed(p95, 3)} ms | {pylib.fixed(p99, 3)} ms | `
					.. `{pylib.fixed(report.rps(batch, "noise"), 1)} | {noise_p95} | {pylib.numberRepr(noise_errors)} |`
			)
		end
	end
	print("\n## Foreground measurements by app\n")
	print("Each cell shows valid requests/s, p95 and p99.\n")
	print("| App | NeoCloud clean | NeoCloud noisy | OpenResty clean | OpenResty noisy |")
	print("| --- | ---: | ---: | ---: | ---: |")
	for _, app in report.APPS do
		local values = { app }
		for _, runtime in report.RUNTIMES do
			for _, profile in report.PROFILES do
				local batch = groups[groupKey(runtime, profile)]
				local function scope(t) return t.per_app[app] end
				local p95 = report.latency(batch, scope, "p(95)")
				local p99 = report.latency(batch, scope, "p(99)")
				local rates = {}
				for _, t in batch do
					table.insert(rates, (t.per_app[app].total - t.per_app[app].errors) / t.seconds)
				end
				table.insert(values, `{pylib.fixed(pylib.median(rates), 1)}/s · {pylib.fixed(p95, 3)} ms · {pylib.fixed(p99, 3)} ms`)
			end
		end
		print("| " .. table.concat(values, " | ") .. " |")
	end
end

if pylib.isMain("report.luau") then
	pylib.exit(function(argv)
		report.print_report(report.read_trials(argv[1]))
		return 0
	end)
end

return report
