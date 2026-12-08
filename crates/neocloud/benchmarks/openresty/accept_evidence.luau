--!nonstrict
-- Verify GitHub Actions calibration provenance shared by the service benchmarks.
--
-- Lute has no zip reader, so the artifact archive is read with the `unzip` and `zipinfo` programs (`unzip -Z1`
-- lists names, `unzip -p` prints an entry, `unzip -Z -T` gives an entry's timestamp), as the importers' hosts
-- (GitHub's Ubuntu runner, macOS) all have them.

local pylib = require("../../../neoc/benchmarks/lib/pylib")

local evidence = {}

evidence.REPO = "flying-dice/neoc"

function evidence.sha(data: string): string
	return pylib.sha256(data)
end

--- `gh api ... repos/<REPO>/<path>`: the response body (binary-safe); raises when gh fails.
function evidence.github(path: string, ...: string): string
	local argv = { "gh", "api" }
	for _, option in { ... } do
		table.insert(argv, option)
	end
	table.insert(argv, `repos/{evidence.REPO}/{path}`)
	local result = pylib.run(argv)
	if result.code ~= 0 then
		error(`Command '{table.concat(argv, " ")}' returned non-zero exit status {result.code}.`, 0)
	end
	return result.stdout
end

function evidence.calibration_run(run_id: number, workflow: string, attempt: number?, expected_source: string?)
	local run = pylib.loads(evidence.github(`actions/runs/{run_id}`))
	local head = run.head_sha
	if
		run.path ~= workflow
		or run.event ~= "workflow_dispatch"
		or run.head_branch ~= "main"
		or run.head_repository.full_name ~= evidence.REPO
		or run.status ~= "completed"
		or not (type(head) == "string" and #head == 40 and string.match(head, "^[0-9a-f]+$"))
	then
		error(`expected a completed manual main-branch run of {workflow}`, 0)
	end
	if expected_source ~= nil and head ~= expected_source then
		error("GitHub run measured a different source revision", 0)
	end
	if attempt == nil then
		attempt = run.run_attempt
	end
	if not (1 <= attempt and attempt <= run.run_attempt) then
		error("attempt is outside the recorded GitHub run history", 0)
	end
	local jobs = pylib.loads(evidence.github(`actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100`)).jobs
	local artifacts = pylib.loads(evidence.github(`actions/runs/{run_id}/artifacts?per_page=100`)).artifacts
	return run, attempt, jobs, artifacts
end

-- A zip archive on disk (zipfile.ZipFile): namelist(), read(name), date_time(name), close().
local Archive = {}
Archive.__index = Archive

function evidence.open_archive(data: string)
	local dir = pylib.mkdtemp("w50-zip-")
	local path = pylib.join(dir, "artifact.zip")
	pylib.write(path, data)
	local listing = pylib.run({ "unzip", "-Z1", path })
	if listing.code ~= 0 then
		pylib.rmtree(dir)
		error("File is not a zip file", 0)
	end
	return setmetatable({ dir = dir, path = path, names = pylib.splitlines(listing.stdout) }, Archive)
end

function Archive:namelist(): { string }
	return self.names
end

function Archive:read(name: string): string
	local result = pylib.run({ "unzip", "-p", self.path, name })
	if result.code ~= 0 then
		error(`There is no item named '{name}' in the archive`, 0)
	end
	return result.stdout
end

--- The entry's timestamp as a sortable `yyyymmdd.hhmmss` string.
function Archive:date_time(name: string): string
	local result = pylib.run({ "unzip", "-Z", "-T", self.path, name })
	local stamp = string.match(result.stdout, "%d%d%d%d%d%d%d%d%.%d%d%d%d%d%d")
	if result.code ~= 0 or not stamp then
		error(`There is no item named '{name}' in the archive`, 0)
	end
	return stamp
end

function Archive:close()
	if self.dir then
		pylib.rmtree(self.dir)
		self.dir = nil
	end
end

function evidence.measurement_archive(jobs, artifacts, job_name: string, artifact_name: string)
	local matching_jobs = {}
	for _, job in jobs do
		if job.name == job_name then
			table.insert(matching_jobs, job)
		end
	end
	if #matching_jobs ~= 1 or matching_jobs[1].conclusion ~= "success" then
		error(`missing successful measurement job: {job_name}`, 0)
	end
	local matching_artifacts = {}
	for _, item in artifacts do
		if item.name == artifact_name and not item.expired then
			table.insert(matching_artifacts, item)
		end
	end
	if #matching_artifacts ~= 1 then
		error(`missing unique, non-expired measurement artifact: {artifact_name}`, 0)
	end
	local artifact = matching_artifacts[1]
	local data = evidence.github(`actions/artifacts/{pylib.numberRepr(artifact.id)}/zip`)
	if `sha256:{evidence.sha(data)}` ~= artifact.digest then
		error(`GitHub artifact checksum mismatch: {artifact_name}`, 0)
	end
	local archive = evidence.open_archive(data)
	local seen = {}
	for _, name in archive:namelist() do
		if seen[name] then
			archive:close()
			error(`duplicate artifact entries: {artifact_name}`, 0)
		end
		seen[name] = true
	end
	return matching_jobs[1], artifact, archive
end

function evidence.verify_trial_order(archive, expected: { string })
	local timestamps = {}
	for _, name in expected do
		table.insert(timestamps, archive:date_time(name))
	end
	-- sorted(set(timestamps)): strictly increasing
	for i = 2, #timestamps do
		if not (timestamps[i - 1] < timestamps[i]) then
			error("raw trial timestamps do not match the alternating trial order", 0)
		end
	end
end

function evidence.source_receipt(run, attempt, job, artifact, encoded: string, trials)
	return pylib.ordered({
		run = run.html_url,
		attempt = attempt,
		job = job.html_url,
		source = run.head_sha,
		artifact_id = artifact.id,
		artifact_digest = artifact.digest,
		snapshot_sha256 = evidence.sha(encoded),
		raw_trial_sha256 = trials,
	}, { "run", "attempt", "job", "source", "artifact_id", "artifact_digest", "snapshot_sha256", "raw_trial_sha256" })
end

return evidence
