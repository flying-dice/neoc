--!nonstrict
-- Import a verified GitHub-hosted ten-app calibration and its source receipts.
--
--   scripts/lute.sh run accept.luau RUN [--profile all|cpu|io] [--attempt N] [--source SHA] [--output DIR]

local pylib = require("../../../../neoc/benchmarks/lib/pylib")
local evidence = require("../accept_evidence")
local grade_hosted = require("./grade_hosted")
local regression = require("./regression")
local report = require("./report")

local accept = {}

local WORKFLOW = ".github/workflows/performance-neighbors.yml"
local OPERATIONS = { "cpu", "io" }
local FIXTURES = {
	"../compose.yaml", "../Dockerfile.openresty", "compose.yaml", "delay.conf", "gateway.conf",
	"load.js", "neocloud.luau", "nginx.conf", "openresty.lua", "run.sh", "start-neighbors.sh",
}
local RUNTIMES, PROFILES = report.RUNTIMES, report.PROFILES

local function fail(message: string)
	error(message, 0)
end

local function escape(s: string): string
	return (string.gsub(s, "[%^%$%(%)%%%.%[%]%*%+%-%?]", "%%%0"))
end

local function contains(list, value): boolean
	return table.find(list, value) ~= nil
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

--- Where this script lives and the repository root (HERE.parents[4]).
local function locations()
	local here = pylib.dirname(pylib.resolve(require("@lute/process").args[1]))
	return here, pylib.parent(here, 5)
end

function accept.revision_fixtures(revision: string)
	local here, root = locations()
	local fixtures = {}
	for _, name in FIXTURES do
		local absolute = pylib.resolve(pylib.join(here, name))
		local relative = string.sub(absolute, #root + 2)
		local result = pylib.run({ "git", "-C", root, "show", `{revision}:{relative}` })
		if result.code ~= 0 then
			fail(`Command 'git show {revision}:{relative}' returned non-zero exit status {result.code}.`)
		end
		fixtures[name] = evidence.sha(result.stdout)
	end
	return pylib.ordered(fixtures, FIXTURES)
end

function accept.calibration_artifact(archive, operation: string, run, attempt: number, fixtures)
	local files = archive:namelist()
	local encoded = archive:read("baseline.json")
	local checksum = evidence.sha(encoded)
	local words = {}
	for word in string.gmatch(archive:read("baseline.sha256"), "%S+") do
		table.insert(words, word)
	end
	if not (#words == 2 and words[1] == checksum and words[2] == "baseline.json") then
		fail("baseline checksum mismatch")
	end
	local snapshot = pylib.loads(encoded)
	if
		not (
			snapshot.schema == 1
			and snapshot.operation == operation
			and snapshot.mode == "calibrate"
			and snapshot.source == run.head_sha
			and snapshot.run == pylib.numberRepr(run.id)
			and snapshot.attempt == pylib.numberRepr(attempt)
			and pylib.equal(snapshot.gate, { passed = true, problems = pylib.array({}) })
		)
	then
		fail("baseline does not record a successful calibration from this run and attempt")
	end
	if not pylib.equal(snapshot.fixtures, fixtures) then
		fail("fixture checksums do not match the calibrated source revision")
	end
	local runner = snapshot.runner
	if
		not (
			runner.profile == grade_hosted.HOSTED_PROFILE
			and runner.arch == "x86_64"
			and runner.cpu_model ~= ""
			and not pylib.isNull(runner.cpu_model)
			and pylib.equal(runner.allocation, pylib.array({ "runtime=0,1;2CPU;2GiB", "load=2;1CPU", "backends=3;1CPU shared" }))
			and runner.neocloud_pool_size == 2
			and runner.neocloud_http_concurrency == 8
			and snapshot.runner_image ~= ""
			and not pylib.isNull(snapshot.runner_image)
		)
	then
		fail("incompatible hosted runner")
	end
	local provenance = pylib.splitlines(archive:read("trials/provenance.txt"))
	local required_provenance = {
		`{run.html_url} attempt {attempt} (calibrate)`,
		`source revision {run.head_sha}`,
		"NeoCloud HTTP concurrency per VM=8",
		"NeoCloud VMs per app=2, 2 Tokio threads",
		"OpenResty topology=isolated",
		"load CPU quota=1 cpuset=2",
	}
	local hasDocker = false
	for _, line in provenance do
		if pylib.startsWith(line, "docker x86_64 4 vCPUs ") then
			hasDocker = true
		end
	end
	local requiredPresent = true
	for _, line in required_provenance do
		if not contains(provenance, line) then
			requiredPresent = false
		end
	end
	if not pylib.equal(pylib.array(provenance), snapshot.provenance) or not requiredPresent or not hasDocker then
		fail("runner or source provenance mismatch")
	end
	local services = { neocloud = true }
	for service in grade_hosted.control_images(snapshot) do
		services[service] = true
	end
	local digest = string.rep("[0-9a-f]", 64)
	for service in services do
		local found = false
		for _, line in provenance do
			if service == "neocloud" or service == "openresty" then
				found = found
					or string.match(line, `^{escape(service)} sha256:{digest} NanoCPUs=2000000000 MemoryBytes=2147483648 Cpuset=0,1$`)
						~= nil
			else
				found = found
					or string.match(line, `^{escape(service)} sha256:{digest} NanoCPUs=1000000000 MemoryBytes=[1-9]%d* Cpuset=3$`)
						~= nil
			end
		end
		if not found then
			fail(`unexpected host allocation: {service}`)
		end
	end
	if pylib.strip(archive:read("trials/report.md")) == "" then
		fail("missing per-app report")
	end
	local trial_names, names = {}, {}
	for _, runtime in RUNTIMES do
		for _, profile in PROFILES do
			for round_no = 1, 3 do
				local name = `trials/{runtime}-{profile}-{round_no}.json`
				trial_names[name] = { runtime, profile, round_no }
				table.insert(names, name)
			end
		end
	end
	local actual = {}
	for _, file in files do
		if pylib.startsWith(file, "trials/") and pylib.endsWith(file, ".json") then
			actual[file] = true
		end
	end
	if not sameKeys(actual, trial_names) then
		fail("missing or unexpected raw trials")
	end
	local odd_round = { { "neocloud", "clean" }, { "openresty", "clean" }, { "openresty", "noisy" }, { "neocloud", "noisy" } }
	local even_round = { odd_round[3], odd_round[4], odd_round[1], odd_round[2] }
	local order = {}
	for round_no, round in { odd_round, even_round, odd_round } do
		for _, pair in round do
			table.insert(order, `trials/{pair[1]}-{pair[2]}-{round_no}.json`)
		end
	end
	evidence.verify_trial_order(archive, order)
	local trial_hashes = {}
	local trials = {}
	table.sort(names)
	for _, name in names do
		local runtime, profile, round_no = trial_names[name][1], trial_names[name][2], trial_names[name][3]
		local raw = archive:read(name)
		local trial = pylib.loads(raw)
		if
			not (
				trial.runtime == runtime
				and trial.profile == profile
				and trial.seed == 47000 + round_no
				and trial.rate == 600
				and trial.seconds == 8
				and trial.foreground_vus == 256
				and trial.noise_vus == (if profile == "noisy" then 8 else 0)
			)
		then
			fail(`unexpected trial settings: {name}`)
		end
		table.insert(trials, trial)
		trial_hashes[name] = evidence.sha(raw)
	end
	if not pylib.equal(snapshot.trials, pylib.array(trials)) then
		fail("baseline trials differ from the raw measurements")
	end
	regression.summarize(snapshot)
	return encoded, trial_hashes
end

function accept.import_run(run_id: number, operations: { string }, output: string, attempt: number?, expected_source: string?)
	local here = locations()
	local run, attempt2, jobs, artifacts = evidence.calibration_run(run_id, WORKFLOW, attempt, expected_source)
	local fixtures = accept.revision_fixtures(run.head_sha)
	local verified = {}
	for _, operation in operations do
		local job, artifact, archive = evidence.measurement_archive(
			jobs, artifacts, `Measure {operation} interference`, `neocloud-neighbors-{operation}-{attempt2}`
		)
		local ok, encoded, trials = pcall(accept.calibration_artifact, archive, operation, run, attempt2, fixtures)
		archive:close()
		if not ok then
			error(encoded, 0)
		end
		verified[operation] = { encoded, evidence.source_receipt(run, attempt2, job, artifact, encoded, pylib.ordered(trials)) }
	end

	pylib.mkdirs(output)
	for _, operation in operations do
		local encoded, proof = verified[operation][1], verified[operation][2]
		local name = `reference-github-hosted-{operation}`
		pylib.write(pylib.join(output, `{name}.json`), encoded)
		pylib.write(pylib.join(output, `{name}.source.json`), pylib.dumps(proof, { indent = 2 }) .. "\n")
		print(`{operation} {proof.job} at {proof.source}`)
	end
	return here
end

function accept.main(argv: { string }): number
	local here = locations()
	local args = pylib.parseArgs(argv, {
		{ name = "run", kind = "int" },
		{ name = "--profile", choices = { "all", "cpu", "io" }, default = "all" },
		{ name = "--attempt", kind = "int" },
		{ name = "--source" },
		{ name = "--output", default = here },
	})
	local operations = if args.profile == "all" then OPERATIONS else { args.profile }
	local ok, failure = pcall(accept.import_run, args.run, operations, args.output, args.attempt, args.source)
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
