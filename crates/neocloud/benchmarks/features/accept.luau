--!nonstrict
-- Import a successful main-branch calibration and keep its GitHub provenance.
--
--   scripts/lute.sh run crates/neocloud/benchmarks/features/accept.luau RUN SUITE [--attempt N] [--output DIR]
--
-- Needs `gh`, and `unzip` and `gzip` on the PATH: Lute has no archive or compression library, so the artifact is read
-- with `unzip` and the raw trials are kept with `gzip -n -9` (no timestamp or name in the header). The Python tool wrote
-- the same member under Python's gzip header (OS byte 255 instead of gzip's 3); a snapshot's recorded digest is always
-- of the file written, so earlier receipts stay valid.

local pylib = require("../../../neoc/benchmarks/lib/pylib")
local cli_cases = require("./cli_cases")
local paired = require("../../../neoc/benchmarks/openresty/paired")

local HERE = pylib.dirname(pylib.resolve((debug.info(1, "s"))))

local accept = {}

accept.REPO = "flying-dice/neoc"
--- The files a feature round leaves that a calibration keeps as its raw trials: the spec runner's requested ids and merged
--- receipts for the Luau lanes, pytest's selection and receipt rows for the one pytest lane (`neocloud-ui`).
function accept.round_files(suite: string): { string }
	if suite == "neocloud-ui" then
		return { "selection.json", "receipts.jsonl" }
	end
	return { "ids.txt", "receipts.json" }
end

accept.SUITES = {
	"modules",
	"cli",
	"platform",
	"neoc",
	"neoc-host",
	"neocloud-api",
	"neocloud-ui",
	"neocloud-embedded",
	"neocloud-offline",
	"embedding",
}
accept.WORKFLOW = ".github/workflows/performance-matrix.yml"

--- `gh api repos/<REPO>/<path>` as JSON. Replaceable (the tests do).
function accept.api(path)
	local result = pylib.run({ "gh", "api", `repos/{accept.REPO}/{path}` })
	if result.code ~= 0 then
		error(`gh api {path} failed: {result.stderr}`, 0)
	end
	return pylib.loads(result.stdout)
end

--- The bytes of an artifact's zip. Replaceable.
function accept.artifact_zip(id)
	local result = pylib.run({ "gh", "api", `repos/{accept.REPO}/actions/artifacts/{id}/zip` })
	if result.code ~= 0 then
		error(`gh api artifact {id} failed: {result.stderr}`, 0)
	end
	return result.stdout
end

--- A job's log text. Replaceable.
function accept.job_log(id)
	local result = pylib.run({ "gh", "api", `repos/{accept.REPO}/actions/jobs/{id}/logs` })
	if result.code ~= 0 then
		error(`gh api job log {id} failed: {result.stderr}`, 0)
	end
	return result.stdout
end

function accept.verify_control_inputs(revision, files)
	local root = pylib.parent(HERE, 4)
	local argv = { "git", "diff", "--name-only", revision, "--" }
	for _, file in files do
		table.insert(argv, file)
	end
	local changed = pylib.splitlines(pylib.output(argv, { cwd = root }))
	if #changed > 0 then
		error("calibration differs from the current fixtures: " .. table.concat(changed, ", "), 0)
	end
end

local function set_equal(a, b): boolean
	return pylib.equal(pylib.array(pylib.sortedKeys(a)), pylib.array(pylib.sortedKeys(b)))
end

local function name_set(list)
	local set = {}
	for _, item in list do
		set[item] = true
	end
	return set
end

local function find(items, predicate)
	for _, item in items do
		if predicate(item) then
			return item
		end
	end
	return nil
end

function accept.import_run(run_id, suite, output, attempt)
	local run = accept.api(`actions/runs/{run_id}`)
	if
		run.path ~= accept.WORKFLOW
		or run.event ~= "workflow_dispatch"
		or run.head_branch ~= "main"
		or run.head_repository.full_name ~= accept.REPO
	then
		error("expected a manual main-branch run of the performance matrix", 0)
	end
	if attempt == nil then
		attempt = run.run_attempt
	end
	if not (attempt >= 1 and attempt <= run.run_attempt) then
		error("attempt is outside the recorded GitHub run history", 0)
	end
	local lane = if suite == "cli" then "modules" else suite
	local jobs = accept.api(`actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100`).jobs
	local job = find(jobs, function(j)
		return j.name == `measure ({lane})`
	end)
	if not job or job.conclusion ~= "success" then
		error(`missing successful job for {lane}, attempt {attempt}`, 0)
	end
	local artifacts = accept.api(`actions/runs/{run_id}/artifacts?per_page=100`).artifacts
	local artifact = find(artifacts, function(a)
		return a.name == `perf-{lane}-{attempt}`
	end)
	if not artifact or artifact.expired then
		error("missing or expired measurement artifact", 0)
	end
	local data = accept.artifact_zip(artifact.id)
	local digest = "sha256:" .. pylib.sha256(data)
	if digest ~= artifact.digest then
		error("artifact checksum mismatch", 0)
	end

	local scratch = pylib.mkdtemp("w50-accept-")
	local archive = scratch .. "/artifact.zip"
	pylib.write(archive, data)
	local ok, failure = pcall(function()
		local names = {}
		local listing = pylib.run({ "unzip", "-Z1", archive })
		if listing.code ~= 0 then
			error("the measurement artifact is not a zip archive: " .. listing.stderr, 0)
		end
		for _, name in pylib.splitlines(listing.stdout) do
			table.insert(names, name)
		end
		local present = name_set(names)
		local function member(name)
			local result = pylib.run({ "unzip", "-p", archive, name })
			if result.code ~= 0 or not present[name] then
				error(`KeyError: There is no item named '{name}' in the archive`, 0)
			end
			return result.stdout
		end
		local function read(name)
			return pylib.loads(member(name))
		end
		local provenance = member("provenance.txt")
		local on_line = false
		for _, line in pylib.splitlines(provenance) do
			if line == run.head_sha then
				on_line = true
			end
		end
		if not on_line then
			error("artifact source mismatch", 0)
		end
		if present["run.json"] then
			local receipt = read("run.json")
			if receipt.mode ~= "calibrate" or receipt.run ~= tostring(run_id) or receipt.sha ~= run.head_sha then
				error("not a matching calibration", 0)
			end
		else
			-- Earlier workflows recorded their MODE in the Actions step environment.
			local log = accept.job_log(job.id)
			local matched = false
			for _, line in pylib.splitlines(log) do
				if string.find(line, "%sMODE: calibrate%s*$") then
					matched = true
				end
			end
			if not matched then
				error("missing calibration receipt", 0)
			end
		end
		local name = if suite == "modules" then "modules.json" else `{suite}/baseline.json`
		local encoded = member(name)
		local reference = pylib.loads(encoded)
		local raw = {}
		local has_raw = false
		if suite == "modules" then
			if not pylib.equal(reference.control.inputs, paired.build_inputs()) then
				error("module calibration uses different dependency or service inputs", 0)
			end
			local rows = paired.cases().cases
			for _, spec in { { "cases", true }, { "neoc_only", false } } do
				local section, timed = spec[1], spec[2]
				local expected, observed = {}, {}
				for _, row in rows do
					if row.comparator.timed == timed then
						expected[row.id] = paired.fixture_id(row)
					end
				end
				for key, item in reference[section] or {} do
					observed[key] = item.fixture
				end
				if not pylib.equal(expected, observed) then
					error(`module calibration has stale or missing {section} fixtures`, 0)
				end
			end
			if reference.source ~= run.head_sha or paired.bad_report(reference) or reference.rounds < 7 then
				error("incomplete or invalid paired module report", 0)
			end
		elseif suite == "platform" then
			accept.verify_control_inputs(run.head_sha, {
				"crates/neocloud/benchmarks/features/platform",
				"crates/neoc/benchmarks/openresty/Dockerfile.openresty",
				"crates/neoc/benchmarks/openresty/openresty-rocks.txt",
			})
			if
				not read("platform/gate.json").passed
				or reference.rounds < 3
				or reference.source ~= run.head_sha
				or not set_equal(reference.cases, name_set({ "env", "node", "kv", "queue", "cron" }))
			then
				error("platform calibration failed", 0)
			end
			for _, item in names do
				if pylib.startsWith(item, "platform/") and pylib.endsWith(item, ".jsonl") then
					raw[item] = member(item)
					has_raw = true
				end
			end
			if not has_raw then
				error("missing paired platform trials", 0)
			end
		elseif suite ~= "cli" then
			local gate = read(`{suite}/gate.json`)
			if not gate.passed or reference.configuration.suite ~= suite or reference.rounds < 3 or next(reference.tests) == nil then
				error("incomplete feature run", 0)
			end
			-- Preserve the duration of each phase. Pytest console logs can contain
			-- machine paths or transient fixture credentials and stay in the artifact.
			for _, item in names do
				local prefix = suite .. "/round-"
				if pylib.startsWith(item, prefix) then
					local round, file = string.match(string.sub(item, #prefix + 1), "^(%d+)/(.*)$")
					if round and table.find(accept.round_files(suite), file) then
						raw[item] = member(item)
						has_raw = true
					end
				end
			end
			for number = 1, reference.rounds do
				for _, file in accept.round_files(suite) do
					local text = raw[`{suite}/round-{string.format("%02d", number)}/{file}`]
					if text == nil or text == "" then
						error("missing feature execution receipts", 0)
					end
				end
			end
		else
			accept.verify_control_inputs(run.head_sha, {
				"crates/neocloud/benchmarks/features/cli_cases.luau",
				"crates/neocloud/benchmarks/features/cli-in-container.sh",
				"crates/neoc/benchmarks/openresty/Dockerfile.openresty",
				"crates/neoc/benchmarks/openresty/openresty-rocks.txt",
			})
			if
				not read("cli/gate.json").passed
				or reference.source ~= run.head_sha
				or not set_equal(reference.cases, name_set(cli_cases.CASES))
				or reference.rounds < 3
			then
				error("incomplete CLI calibration", 0)
			end
			for _, item in names do
				if pylib.startsWith(item, "cli/") and pylib.endsWith(item, "trials.jsonl") then
					raw[item] = member(item)
					has_raw = true
				end
			end
			for _, case in pylib.keys(reference.cases) do
				local text = raw[`cli/{case}/trials.jsonl`]
				if text == nil or text == "" then
					error("missing paired CLI samples", 0)
				end
			end
		end
		local proof = pylib.ordered({
			run = run.html_url,
			attempt = attempt,
			job = job.html_url,
			source = run.head_sha,
			artifact_id = artifact.id,
			artifact_digest = digest,
			snapshot_sha256 = pylib.sha256(encoded),
		}, { "run", "attempt", "job", "source", "artifact_id", "artifact_digest", "snapshot_sha256" })
		pylib.mkdirs(output)
		pylib.write(`{output}/{suite}.json`, encoded)
		local hardware = {}
		local hardware_order = {}
		for _, spec in { { "cpu_model", "Model name" }, { "cpu_count", "CPU(s)" }, { "architecture", "Architecture" } } do
			for _, line in pylib.splitlines(provenance) do
				if pylib.startsWith(line, spec[2] .. ":") then
					local value = string.match(string.sub(line, #spec[2] + 2), "^[ \t]+(.+)$")
					if value then
						hardware[spec[1]] = pylib.strip(value)
						table.insert(hardware_order, spec[1])
						break
					end
				end
			end
		end
		for _, line in pylib.splitlines(provenance) do
			local kernel = string.match(line, "^Linux %S+ (%S+)")
			if kernel then
				hardware.kernel = kernel
				table.insert(hardware_order, "kernel")
				break
			end
		end
		if #hardware_order > 0 then
			proof.runner_hardware = pylib.ordered(hardware, hardware_order)
			pylib.ordered(proof, {
				"run",
				"attempt",
				"job",
				"source",
				"artifact_id",
				"artifact_digest",
				"snapshot_sha256",
				"runner_hardware",
			})
		end
		local proof_order = pylib.keys(proof)
		if has_raw then
			local plain = scratch .. "/raw.json"
			pylib.write(plain, pylib.dumps(raw, { sortKeys = true }))
			local compressed = pylib.run({ "gzip", "-n", "-9", "-c", plain })
			if compressed.code ~= 0 then
				error("gzip failed: " .. compressed.stderr, 0)
			end
			pylib.write(`{output}/{suite}.raw.json.gz`, compressed.stdout)
			proof.raw_sha256 = pylib.sha256(compressed.stdout)
			table.insert(proof_order, "raw_sha256")
		end
		pylib.ordered(proof, proof_order)
		pylib.write(`{output}/{suite}.source.json`, pylib.dumps(proof, { indent = 2 }) .. "\n")
		print(`{suite}: {proof.job} at {proof.source}`)
	end)
	pylib.rmtree(scratch)
	if not ok then
		error(failure, 0)
	end
end

local function main(argv)
	local args = pylib.parseArgs(argv, {
		{ name = "run", kind = "int" },
		{ name = "suite" },
		{ name = "--attempt", kind = "int" },
		{ name = "--output", default = HERE .. "/references" },
	})
	if not table.find(accept.SUITES, args.suite) then
		error({ usage = `argument suite: invalid choice: '{args.suite}'` }, 0)
	end
	accept.import_run(args.run, args.suite, args.output, args.attempt)
	return 0
end

if pylib.isMain("accept.luau") then
	pylib.exit(main)
end

return accept
