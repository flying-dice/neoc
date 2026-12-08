--!nonstrict
-- Protect the GitHub provenance chain used to promote timing evidence.
-- scripts/lute.sh run crates/neocloud/benchmarks/features/test_accept.luau   (needs `zip`, `unzip` and `gzip`)
local pylib = require("../../../neoc/benchmarks/lib/pylib")
local t = require("../../../neoc/benchmarks/lib/unittest")
local accept = require("./accept")

local originals = { api = accept.api, artifact_zip = accept.artifact_zip, job_log = accept.job_log }

local function fresh()
	local run = {
		path = accept.WORKFLOW,
		event = "workflow_dispatch",
		head_branch = "main",
		head_repository = { full_name = accept.REPO },
		head_sha = string.rep("a", 40),
		run_attempt = 2,
		html_url = "run-url",
	}
	local job = { name = "measure (neoc)", conclusion = "success", html_url = "job-url" }
	local artifact = { id = 17, name = "perf-neoc-1", expired = false }
	local files = {
		["provenance.txt"] = run.head_sha,
		["run.json"] = pylib.dumps({ mode = "calibrate", run = "1", sha = run.head_sha }),
		["neoc/gate.json"] = '{"passed": true}',
		["neoc/baseline.json"] = '{"configuration":{"suite":"neoc"},"rounds":3,"tests":{"example":{}}}',
	}
	for number = 1, 3 do
		files[string.format("neoc/round-%02d/ids.txt", number)] = "neoc/test_001_x::example\n"
		files[string.format("neoc/round-%02d/receipts.json", number)] = '{"complete":true,"exit":0,"tests":[]}'
	end
	return { run = run, job = job, artifact = artifact, files = files }
end

--- Imports the fixture into a scratch directory and runs `check(destination)`; the import's error, if any, is raised.
local function import_fixture(state, corrupt_digest, check)
	pylib.withTempDir(function(directory)
		local destination = directory .. "/references"
		local staging = directory .. "/staging"
		pylib.mkdirs(staging)
		local names = {}
		for name, content in state.files do
			pylib.mkdirs(staging .. "/" .. pylib.dirname(name))
			pylib.write(staging .. "/" .. name, content)
			table.insert(names, name)
		end
		table.sort(names)
		local argv = { "zip", "-q", directory .. "/artifact.zip" }
		for _, name in names do
			table.insert(argv, name)
		end
		local zipped = pylib.run(argv, { cwd = staging })
		t.assertEqual(zipped.code, 0, zipped.stderr)
		local data = pylib.read(directory .. "/artifact.zip")
		state.artifact.digest = if corrupt_digest then "sha256:" .. string.rep("0", 64) else "sha256:" .. pylib.sha256(data)
		local responses = {
			["actions/runs/1"] = state.run,
			["actions/runs/1/attempts/1/jobs?per_page=100"] = { jobs = { state.job } },
			["actions/runs/1/artifacts?per_page=100"] = { artifacts = { state.artifact } },
		}
		accept.api = function(path)
			return responses[path]
		end
		accept.artifact_zip = function()
			return data
		end
		local ok, err = pcall(accept.import_run, 1, "neoc", destination, 1)
		accept.api, accept.artifact_zip, accept.job_log = originals.api, originals.artifact_zip, originals.job_log
		if not ok then
			error(err, 0)
		end
		if check then
			check(destination)
		end
	end)
end

t.test("prior attempt records digests and raw samples", function()
	import_fixture(fresh(), false, function(destination)
		local source = pylib.readJson(destination .. "/neoc.source.json")
		t.assertEqual(source.attempt, 1)
		for _, pair in { { "snapshot_sha256", "neoc.json" }, { "raw_sha256", "neoc.raw.json.gz" } } do
			t.assertEqual(source[pair[1]], pylib.sha256(pylib.read(destination .. "/" .. pair[2])))
		end
	end)
end)

t.test("changed archive is rejected", function()
	t.assertRaises(function()
		import_fixture(fresh(), true)
	end, "checksum")
end)

t.test("missing round is rejected", function()
	local state = fresh()
	state.files["neoc/round-02/receipts.json"] = nil
	t.assertRaises(function()
		import_fixture(state, false)
	end, "receipts")
end)

t.test("a Luau lane keeps ids.txt and receipts.json; the pytest ui lane keeps selection.json and receipts.jsonl", function()
	t.assertEqual(accept.round_files("neoc"), { "ids.txt", "receipts.json" })
	t.assertEqual(accept.round_files("neocloud-api"), { "ids.txt", "receipts.json" })
	t.assertEqual(accept.round_files("neocloud-ui"), { "selection.json", "receipts.jsonl" })
end)

t.test("check run is rejected", function()
	local state = fresh()
	state.files["run.json"] = string.gsub(state.files["run.json"], "calibrate", "check")
	t.assertRaises(function()
		import_fixture(state, false)
	end, "calibration")
end)

t.test("failed measurement is rejected", function()
	local state = fresh()
	state.job.conclusion = "failure"
	t.assertRaises(function()
		import_fixture(state, false)
	end, "successful job")
end)

t.run()
