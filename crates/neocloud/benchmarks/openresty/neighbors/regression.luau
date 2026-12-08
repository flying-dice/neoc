--!nonstrict
-- Record and grade the isolated ten-app workload on a fixed hosted profile.
--
--   scripts/lute.sh run regression.luau SAMPLES --operation cpu|io --profile P --cpu-model M --snapshot FILE [--baseline FILE]

local pylib = require("../../../../neoc/benchmarks/lib/pylib")
local report = require("./report")

local regression = {}

local APPS, PROFILES, RUNTIMES = report.APPS, report.PROFILES, report.RUNTIMES
local PERCENTILES = { "p(95)", "p(99)" }
local SETTINGS = { "seed", "rate", "seconds", "foreground_vus", "noise_operation", "openresty_topology" }

local function fail(message: string)
	error(message, 0)
end

local function truthy(v): boolean
	return v ~= nil and v ~= false and v ~= 0 and v ~= pylib.null and v ~= ""
end

local function medianOf(batch, pick): number
	local values = {}
	for _, t in batch do
		table.insert(values, pick(t))
	end
	return pylib.median(values)
end

--- Returns ({traffic = {...}, noise_clients = {...}}, measurements) where measurements[runtime|profile] =
--- {order = {metric names}, [name] = value} and measurements.order lists the runtime|profile keys.
function regression.summarize(snapshot)
	local trials = snapshot.trials
	local groups, order = {}, {}
	for _, runtime in RUNTIMES do
		for _, profile in PROFILES do
			local key = report.groupKey(runtime, profile)
			groups[key] = {}
			table.insert(order, key)
		end
	end
	local noise_clients, noise_count = {}, 0
	for _, trial in trials do
		local runtime, profile = trial.runtime, trial.profile
		local batch = groups[report.groupKey(runtime, profile)]
		if batch == nil then
			fail("unexpected runtime or traffic profile")
		end
		if trial.openresty_topology ~= "isolated" or trial.noise_operation ~= snapshot.operation then
			fail("unexpected isolation topology or noise operation")
		end
		if
			truthy(trial.dropped)
			or truthy(trial.foreground.errors)
			or truthy(trial.neighbours.errors)
			or truthy(trial.noise.errors)
		then
			fail(`{runtime} {profile}: drops or invalid responses`)
		end
		local apps = trial.per_app
		local appCount, sum = 0, 0
		for name, app in apps do
			appCount += 1
			sum += app.total
			if truthy(app.errors) then
				fail(`{runtime} {profile}: missing apps or drops or invalid responses`)
			end
			if not table.find(APPS, name) then
				fail(`{runtime} {profile}: missing apps or drops or invalid responses`)
			end
		end
		if appCount ~= #APPS then
			fail(`{runtime} {profile}: missing apps or drops or invalid responses`)
		end
		if trial.foreground.total ~= sum then
			fail(`{runtime} {profile}: inconsistent foreground counts`)
		end
		if trial.foreground.total < trial.rate * trial.seconds - 1 then
			fail(`{runtime} {profile}: foreground trace ended early`)
		end
		if profile == "noisy" then
			if not noise_clients[trial.noise_vus] then
				noise_clients[trial.noise_vus] = true
				noise_count += 1
			end
			if not truthy(trial.noise_vus) or trial.noise.total < 1 then
				fail(`{runtime} {profile}: no completed noisy work`)
			end
		elseif truthy(trial.noise_vus) or truthy(trial.noise.total) then
			fail(`{runtime} {profile}: unexpected noisy work`)
		end
		table.insert(batch, trial)
	end

	local signatures = {}
	for _, key in order do
		local rows = {}
		for _, t in groups[key] do
			local tuple = {}
			for _, field in SETTINGS do
				table.insert(tuple, t[field])
			end
			table.insert(rows, pylib.dumps(tuple))
		end
		table.sort(rows)
		table.insert(signatures, rows)
	end
	local expected = signatures[1]
	local unique, uniqueCount = {}, 0
	for _, row in expected do
		if not unique[row] then
			unique[row] = true
			uniqueCount += 1
		end
	end
	local bad = #expected < 3 or uniqueCount ~= #expected or noise_count ~= 1
	for _, signature in signatures do
		if not pylib.equal(pylib.array(signature), pylib.array(expected)) then
			bad = true
		end
	end
	if bad then
		fail("expected at least three matched and uniquely seeded trials")
	end

	local measurements = { order = order }
	for _, key in order do
		local batch = groups[key]
		local runtime, profile = string.match(key, "^(.-)|(.*)$")
		local metrics = { order = {} }
		local function put(name: string, value: number)
			metrics[name] = value
			table.insert(metrics.order, name)
		end
		put("foreground completed", medianOf(batch, function(t) return t.foreground.total end))
		if profile == "noisy" then
			put("noisy work completed", medianOf(batch, function(t) return t.noise.total end))
		end
		for _, app in APPS do
			put(`{app} completed`, medianOf(batch, function(t) return t.per_app[app].total end))
			for _, percentile in PERCENTILES do
				local values = {}
				for _, t in batch do
					table.insert(values, t.per_app[app].latency[percentile])
				end
				for _, value in values do
					if not pylib.isFinite(value) or value <= 0 then
						fail(`{runtime} {profile} {app}: invalid foreground latency`)
					end
				end
				put(`{app} {percentile}`, pylib.median(values))
			end
		end
		measurements[key] = metrics
	end
	local clients = {}
	for value in noise_clients do
		table.insert(clients, value)
	end
	table.sort(clients)
	return { traffic = pylib.array(expected), noise_clients = pylib.array(clients) }, measurements
end

local function endsWithPercentile(name: string): boolean
	return pylib.endsWith(name, PERCENTILES[1]) or pylib.endsWith(name, PERCENTILES[2])
end

function regression.compare(current, baseline, tolerance: number?, latency_floor_ms: number?)
	tolerance = tolerance or 0.15
	latency_floor_ms = latency_floor_ms or 0.25
	local runners, cpus = {}, {}
	for _, snapshot in { current, baseline } do
		local runner = {}
		local source = pylib.get(snapshot, "runner")
		if source then
			for k, v in source do
				runner[k] = v
			end
		end
		table.insert(cpus, pylib.get(runner, "cpu_model"))
		runner.cpu_model = nil
		table.insert(runners, runner)
	end
	local result = pylib.ordered({
		configuration = pylib.array({}),
		cpu_model_changed = cpus[1] ~= cpus[2],
		openresty_drift = pylib.array({}),
		neocloud_regressions = pylib.array({}),
	}, { "configuration", "cpu_model_changed", "openresty_drift", "neocloud_regressions" })
	for _, field in { "schema", "fixtures", "operation" } do
		if not pylib.equal(pylib.get(current, field), pylib.get(baseline, field)) then
			table.insert(result.configuration, `incompatible {field}`)
		end
	end
	if not pylib.equal(runners[1], runners[2]) or next(runners[1]) == nil then
		table.insert(result.configuration, "incompatible runner")
	end
	if #result.configuration > 0 then
		return result
	end
	local traffic, measurements = regression.summarize(current)
	local baseline_traffic, reference = regression.summarize(baseline)
	if not pylib.equal(traffic, baseline_traffic) then
		table.insert(result.configuration, "incompatible traffic settings")
		return result
	end
	for _, key in measurements.order do
		local runtime, profile = string.match(key, "^(.-)|(.*)$")
		local metrics = measurements[key]
		for _, name in metrics.order do
			local now = metrics[name]
			local before = reference[key][name]
			local latency = endsWithPercentile(name)
			local change = if latency then now - before else before - now
			local allowed = before * tolerance + (if latency then latency_floor_ms else 0)
			local magnitude = if runtime == "openresty" then math.abs(change) else change
			if magnitude > allowed then
				local field = if runtime == "openresty" then "openresty_drift" else "neocloud_regressions"
				table.insert(result[field], `{runtime} {profile} {name} moved from {pylib.fixed(before, 3)} to {pylib.fixed(now, 3)}`)
			end
		end
	end
	return result
end

function regression.grade(current, baseline, tolerance: number?, latency_floor_ms: number?): { string }
	local result = regression.compare(current, baseline, tolerance, latency_floor_ms)
	if #result.configuration > 0 then
		return result.configuration
	end
	if result.cpu_model_changed then
		return { "incompatible runner CPU model" }
	end
	local problems = {}
	for _, line in result.openresty_drift do
		table.insert(problems, line)
	end
	for _, line in result.neocloud_regressions do
		table.insert(problems, line)
	end
	return problems
end

local FIXTURE_NAMES = {
	"../compose.yaml", "../Dockerfile.openresty", "compose.yaml", "delay.conf", "gateway.conf",
	"load.js", "neocloud.luau", "nginx.conf", "openresty.lua", "run.sh", "start-neighbors.sh",
}

function regression.snapshot(here: string, path: string, operation: string, profile: string, cpu_model: string)
	local runner = pylib.ordered({
		profile = profile,
		arch = pylib.output({ "uname", "-m" }),
		cpu_model = cpu_model,
		allocation = pylib.array({ "runtime=0,1;2CPU;2GiB", "load=2;1CPU", "backends=3;1CPU shared" }),
		neocloud_pool_size = tonumber(pylib.env("BENCH_VM_POOL_SIZE") or "2"),
		neocloud_http_concurrency = tonumber(pylib.env("BENCH_HTTP_CONCURRENCY") or "1"),
	}, { "profile", "arch", "cpu_model", "allocation", "neocloud_pool_size", "neocloud_http_concurrency" })
	local fixtures = {}
	for _, name in FIXTURE_NAMES do
		fixtures[name] = pylib.sha256(pylib.read(pylib.join(here, name)))
	end
	local trials = {}
	for _, name in pylib.glob(path, "*-*-*.json") do
		table.insert(trials, pylib.readJson(pylib.join(path, name)))
	end
	return pylib.ordered({
		schema = 1,
		operation = operation,
		runner = runner,
		fixtures = pylib.ordered(fixtures, FIXTURE_NAMES),
		source = pylib.output({ "git", "-C", here, "rev-parse", "HEAD" }),
		mode = pylib.env("MODE") or "local",
		run = pylib.env("GITHUB_RUN_ID") or pylib.null,
		attempt = pylib.env("GITHUB_RUN_ATTEMPT") or pylib.null,
		runner_image = pylib.env("ImageVersion") or pylib.null,
		provenance = pylib.array(pylib.splitlines(pylib.read(pylib.join(path, "provenance.txt")))),
		trials = pylib.array(trials),
	}, { "schema", "operation", "runner", "fixtures", "source", "mode", "run", "attempt", "runner_image", "provenance", "trials" })
end

function regression.main(argv: { string }): number
	local args = pylib.parseArgs(argv, {
		{ name = "samples" },
		{ name = "--operation", required = true, choices = { "cpu", "io" } },
		{ name = "--profile", required = true },
		{ name = "--cpu-model", required = true },
		{ name = "--snapshot", required = true },
		{ name = "--baseline" },
		{ name = "--fixtures" },
	})
	-- The folder whose files are hashed as the fixtures and whose checkout names the source revision: this folder,
	-- or, for a replay of an accepted revision, that revision's own checkout (`--fixtures`).
	local here = if args.fixtures then pylib.resolve(args.fixtures) else pylib.dirname(pylib.resolve(require("@lute/process").args[1]))
	local current = regression.snapshot(here, args.samples, args.operation, args.profile, args.cpu_model)
	local ok, problems = pcall(function()
		regression.summarize(current)
		if args.baseline then
			return regression.grade(current, pylib.readJson(args.baseline))
		end
		return {}
	end)
	if not ok then
		if type(problems) == "table" then
			error(problems, 0)
		end
		problems = { tostring(problems) }
	end
	current.gate = pylib.ordered({ passed = #problems == 0, problems = pylib.array(problems) }, { "passed", "problems" })
	if pylib.exists(args.snapshot) then
		error(`[Errno 17] File exists: '{args.snapshot}'`, 0)
	end
	pylib.write(args.snapshot, pylib.dumps(current, { indent = 2 }) .. "\n")
	for _, problem in problems do
		print(problem)
	end
	return if #problems > 0 then 1 else 0
end

if pylib.isMain("regression.luau") then
	pylib.exit(regression.main)
end

return regression
