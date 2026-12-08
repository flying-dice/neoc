--!nonstrict
-- Import a verified GitHub-hosted four-app calibration and its source receipt.
--
--   scripts/lute.sh run accept.luau RUN [--attempt N] [--source SHA] [--require-rock NAME=VERSION] [--output DIR]

local pylib = require("../../../neoc/benchmarks/lib/pylib")
local evidence = require("./accept_evidence")
local report = require("./report")

local accept = {}

local WORKFLOW = ".github/workflows/performance.yml"
local HOSTED_RUNNER = "GitHub-hosted ubuntu-24.04 x86_64 | four Docker CPUs | shared backing CPU"
local ROUTES = { http = true, json = true, projection = true, postgres = true, redis = true, dynamo = true }
local RUNTIMES = { "neocloud", "openresty" }

local function fail(message: string)
	error(message, 0)
end

local function contains(list, value): boolean
	return table.find(list, value) ~= nil
end

local function isSha256Line(line: string): boolean
	local hex = string.match(line, "^sha256:([0-9a-f]+) {")
	return hex ~= nil and #hex == 64
end

local function escape(s: string): string
	return (string.gsub(s, "[%^%$%(%)%%%.%[%]%*%+%-%?]", "%%%0"))
end

local function sameKeys(a, b): boolean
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

function accept.verify_provenance(provenance, runner, run, attempt: number, required_rocks)
	local source = run.head_sha
	local matched = false
	for _, line in provenance do
		if isSha256Line(line) then
			local labels = pylib.loads(string.sub(line, (string.find(line, " ", 1, true)) + 1))
			if pylib.get(labels, "org.opencontainers.image.revision") == source then
				matched = true
			end
		end
	end
	if not matched then
		fail("NeoCloud image revision does not match the calibrated source")
	end
	local required = {
		`source revision {source}`,
		"NeoCloud HTTP concurrency per VM=8",
		"NeoCloud request tracing disabled",
		"cpuset worker=0,1 load=2 postgres=3 redis=3 localstack=3 upstream=3",
		"load CPU quota=1 memory=512 MiB cpuset=2",
		"OpenResty worker_processes 2;",
		"OpenResty listener multi_accept on;",
	}
	local hasDocker = false
	for _, line in provenance do
		if pylib.startsWith(line, "docker x86_64 4 vCPUs ") then
			hasDocker = true
		end
	end
	for _, line in required do
		if not contains(provenance, line) then
			fail("runtime, source or Docker runner profile mismatch")
		end
	end
	if not hasDocker then
		fail("runtime, source or Docker runner profile mismatch")
	end
	local services = { "neocloud", "openresty", "postgres", "redis", "localstack", "upstream" }
	for _, service in services do
		local found = false
		for _, line in provenance do
			if service == "neocloud" or service == "openresty" then
				found = found or line == `{service} NanoCPUs=2000000000 MemoryBytes=2147483648 Cpuset=0,1`
			else
				found = found or string.match(line, `^{escape(service)} NanoCPUs=1000000000 MemoryBytes=[1-9]%d* Cpuset=3$`) ~= nil
			end
		end
		if not found then
			fail(`unexpected host allocation: {service}`)
		end
	end
	local run_line = `GitHub Actions run {run.html_url} (attempt {attempt})`
	local hasImage, hasModel = false, false
	for _, line in runner do
		hasImage = hasImage or string.match(line, "^GitHub%-hosted ubuntu%-24%.04 image %S+ %S+$") ~= nil
		hasModel = hasModel or string.match(line, "^Model name:%s+%S.*$") ~= nil
	end
	if not contains(runner, run_line) or not hasImage or not hasModel then
		fail("GitHub run, attempt or runner model missing from provenance")
	end
	local installed = {}
	for _, line in provenance do
		local fields = pylib.split(line, "\t")
		if #fields == 4 and fields[3] == "installed" then
			installed[fields[1] .. "\0" .. fields[2]] = true
		end
	end
	for _, rock in required_rocks do
		local name, version = string.match(rock, "^([^=]*)=(.*)$")
		if not name or not installed[name .. "\0" .. version] then
			fail(`missing required OpenResty rock: {rock}`)
		end
	end
end

function accept.calibration_artifact(archive, run, attempt: number, required_rocks)
	local encoded = archive:read("baseline.json")
	local snapshot = pylib.loads(encoded)
	if snapshot.runner ~= HOSTED_RUNNER then
		fail("incompatible hosted runner")
	end
	local runner = pylib.splitlines(archive:read("runner.txt"))
	local provenance = pylib.splitlines(archive:read("provenance.txt"))
	local combined = table.clone(provenance)
	for _, line in runner do
		table.insert(combined, line)
	end
	if not pylib.equal(snapshot.provenance, pylib.array(combined)) or pylib.strip(archive:read("report.txt")) == "" then
		fail("baseline provenance or per-app report is incomplete")
	end
	accept.verify_provenance(provenance, runner, run, attempt, required_rocks)
	local modes = { rate = { 64, 400 }, concurrency = { 32, nil } }
	local modeOrder = { "rate", "concurrency" }
	local expected_trials, trial_order = {}, {}
	for round_no = 1, 3 do
		local order = if round_no % 2 == 1 then { "neocloud", "openresty" } else { "openresty", "neocloud" }
		for _, mode in modeOrder do
			for _, runtime in order do
				local name = `{runtime}-{mode}-{round_no}.json`
				expected_trials[name] = { runtime, mode }
				table.insert(trial_order, name)
			end
		end
	end
	local actual = { ["baseline.json"] = true }
	local want = { ["baseline.json"] = true }
	for _, f in archive:namelist() do
		if pylib.endsWith(f, ".json") then
			actual[f] = true
		end
	end
	for name in expected_trials do
		want[name] = true
	end
	if not sameKeys(actual, want) then
		fail("missing or unexpected raw trials")
	end
	evidence.verify_trial_order(archive, trial_order)
	local hashes = {}
	local samples = {}
	for _, name in pylib.sortedKeys(expected_trials) do
		local runtime, mode = expected_trials[name][1], expected_trials[name][2]
		local raw = archive:read(name)
		local trial = pylib.loads(raw)
		local wantVus, wantRate = modes[mode][1], modes[mode][2]
		local rateMatches
		if wantRate == nil then
			rateMatches = pylib.isNull(trial.rate)
		else
			rateMatches = trial.rate == wantRate
		end
		local routes = report.measured_routes(trial)
		if
			not (
				trial.runtime == runtime
				and trial.mode == mode
				and trial.workload == "mixed"
				and trial.duration == 12
				and trial.http_concurrency == 8
				and trial.vus == wantVus
				and rateMatches
			)
			or trial.invalid ~= 0
			or trial.dropped ~= 0
			or not (pylib.isFinite(trial.successful_rps) and trial.successful_rps > 0)
			or not sameKeys(routes, ROUTES)
		then
			fail(`incomplete or invalid trial: {name}`)
		end
		if mode == "rate" and (trial.rate - trial.successful_rps) * trial.duration > 1 then
			fail(`offered load did not complete: {name}`)
		end
		local latencies = { trial.latency }
		for _, key in pylib.keys(trial.per_case) do
			table.insert(latencies, trial.per_case[key])
		end
		for _, latency in latencies do
			local quantiles = {}
			for _, key in { "med", "p(95)", "p(99)", "max" } do
				table.insert(quantiles, latency[key])
			end
			local ok = true
			for i, value in quantiles do
				if not (pylib.isFinite(value) and value > 0) or (i > 1 and quantiles[i - 1] > value) then
					ok = false
				end
			end
			if not ok then
				fail(`invalid latency percentiles: {name}`)
			end
		end
		hashes[name] = evidence.sha(raw)
		table.insert(samples, trial)
	end
	if not pylib.equal(pylib.array(samples), snapshot.samples) then
		fail("baseline samples differ from the raw measurements")
	end
	return encoded, hashes, trial_order
end

function accept.import_run(run_id: number, output: string, attempt: number?, expected_source: string?, required_rocks)
	local run, attempt2, jobs, artifacts = evidence.calibration_run(run_id, WORKFLOW, attempt, expected_source)
	local job, artifact, archive = evidence.measurement_archive(
		jobs, artifacts, "Compare runtimes on standard GitHub-hosted Linux", `neoc-performance-hosted-{attempt2}`
	)
	local ok, encoded, hashes, trial_order = pcall(function()
		local log = evidence.github(`actions/jobs/{pylib.numberRepr(job.id)}/logs`, "--allow-escape-sequences")
		local modes, count = {}, 0
		for line in string.gmatch(log, "[^\r\n]+") do
			local mode = string.match(line, "^%S+%s+MODE: ([%-%w_]+)%s*$")
			if mode and not modes[mode] then
				modes[mode] = true
				count += 1
			end
		end
		if not (count == 1 and modes["hosted-calibrate"]) then
			fail("measurement job did not run in hosted-calibrate mode")
		end
		return accept.calibration_artifact(archive, run, attempt2, required_rocks)
	end)
	archive:close()
	if not ok then
		error(encoded, 0)
	end
	local proof = evidence.source_receipt(run, attempt2, job, artifact, encoded, pylib.ordered(hashes))
	proof.trial_order = pylib.array(trial_order)
	pylib.mkdirs(output)
	pylib.write(pylib.join(output, "reference-github-hosted.json"), encoded)
	pylib.write(pylib.join(output, "reference-github-hosted.source.json"), pylib.dumps(proof, { indent = 2 }) .. "\n")
	print(`four-app service {proof.job} at {proof.source}`)
end

function accept.main(argv: { string }): number
	local here = pylib.dirname(pylib.resolve(require("@lute/process").args[1]))
	local args = pylib.parseArgs(argv, {
		{ name = "run", kind = "int" },
		{ name = "--attempt", kind = "int" },
		{ name = "--source" },
		{ name = "--require-rock", kind = "append" },
		{ name = "--output", default = here },
	})
	local ok, failure = pcall(accept.import_run, args.run, args.output, args.attempt, args.source, args.require_rock)
	if not ok then
		if type(failure) == "table" then
			error(failure, 0)
		end
		error({ systemExit = `Cannot import calibration: {failure}` }, 0)
	end
	return 0
end

if pylib.isMain("accept.luau") then
	pylib.exit(accept.main)
end

return accept
