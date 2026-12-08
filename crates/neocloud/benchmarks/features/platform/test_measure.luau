--!nonstrict
-- Check the platform gate's required workload and timing evidence.
-- scripts/lute.sh run crates/neocloud/benchmarks/features/platform/test_measure.luau
local pylib = require("../../../../neoc/benchmarks/lib/pylib")
local t = require("../../../../neoc/benchmarks/lib/unittest")
local grade_hosted = require("./grade_hosted")
local measure = require("./measure")

local compare_platform, decision, verify_replay_host = grade_hosted.compare_platform, grade_hosted.decision, grade_hosted.verify_replay_host
local grade, valid_report, SAMPLES_PER_TRIAL = measure.grade, measure.valid_report, measure.SAMPLES_PER_TRIAL

local function kv_samples(put, get)
	local operations = {}
	for _ = 1, SAMPLES_PER_TRIAL.kv do
		table.insert(operations, { put_ns = put, get_ns = get })
	end
	return { put_ns = put, get_ns = get, operations = operations }
end

local function times(n, value)
	local out = {}
	for _ = 1, n do
		table.insert(out, value)
	end
	return out
end

local function base_report()
	return {
		schema = 1,
		environment = { runner = "test" },
		selection = { "cron", "kv" },
		rounds = 3,
		errors = {},
		cases = {
			cron = {
				neocloud = times(3, { dispatch_and_commit_ns = 2 }),
				openresty = times(3, { dispatch_and_commit_ns = 1 }),
			},
			kv = {
				neocloud = { kv_samples(1050000, 1000000), kv_samples(1050000, 1000000), kv_samples(1050000, 1000000) },
				openresty = { kv_samples(1000000, 1000000), kv_samples(1000000, 1000000), kv_samples(1000000, 1000000) },
			},
		},
	}
end

local function hosted_reports()
	local accepted = pylib.deepcopy(base_report())
	accepted.source = string.rep("a", 40)
	accepted.environment = { runner = "github-hosted-ubuntu-24.04-x64", cpu_model = "old", fixture = "fixed" }
	local current = pylib.deepcopy(accepted)
	current.source = string.rep("b", 40)
	current.environment.cpu_model = "new"
	local replay = pylib.deepcopy(current)
	replay.source = accepted.source
	return accepted, current, replay
end

local function two(sample)
	return { sample, sample }
end

local function replace_first_two(list, sample)
	list[1], list[2] = sample, sample
end

t.test("gate rejects missing case", function()
	local report = base_report()
	local candidate = pylib.deepcopy(report)
	candidate.cases.cron = nil
	t.assertFalse(valid_report(candidate))
	t.assertEqual(grade(report, candidate, 0.15), { "Incomplete or failed platform samples" })
end)

t.test("gate rejects unpaired samples", function()
	local candidate = pylib.deepcopy(base_report())
	table.remove(candidate.cases.kv.openresty)
	t.assertFalse(valid_report(candidate))
end)

t.test("gate checks neo time and control drift", function()
	local report = base_report()
	local candidate = pylib.deepcopy(report)
	t.assertEqual(#grade(report, candidate, 0.15), 0)
	replace_first_two(candidate.cases.kv.neocloud, kv_samples(4000000, 1000000))
	replace_first_two(candidate.cases.kv.openresty, kv_samples(1000000, 3000000))
	local problems = grade(report, candidate, 0.15)
	t.assertEqual(#problems, 2)
	local found_put, found_get = false, false
	for _, problem in problems do
		found_put = found_put or string.find(problem, "kv/neocloud/put_ns", 1, true) ~= nil
		found_get = found_get or string.find(problem, "kv/openresty/get_ns", 1, true) ~= nil
	end
	t.assertTrue(found_put)
	t.assertTrue(found_get)
end)

t.test("platform replay after cpu change requires unchanged fixtures", function()
	local accepted, current, replay = hosted_reports()
	t.assertTrue(compare_platform(current, accepted).cpu_model_changed)
	t.assertEqual(decision(current, accepted).status, "replay_required")
	t.assertEqual(decision(current, accepted, replay).status, "pass")
	current.environment.fixture = "other"
	t.assertEqual(decision(current, accepted).status, "incompatible")
end)

t.test("platform gate separates control drift and candidate regression", function()
	local accepted, current, replay = hosted_reports()
	replace_first_two(current.cases.kv.neocloud, kv_samples(5000000, 1000000))
	t.assertEqual(decision(current, accepted, replay).status, "regression")
	replace_first_two(replay.cases.kv.openresty, kv_samples(1000000, 3000000))
	t.assertEqual(decision(current, accepted, replay).status, "control_drift")
end)

t.test("platform gate grades the ratio to the reference apart from the self baseline", function()
	local accepted, current, replay = hosted_reports()
	t.assertEqual(#decision(current, accepted, replay).ratio.warnings, 0)
	-- a candidate that is slower than OpenResty by more than 1.5x fails even when it matches its own baseline
	for _, report in { accepted, current, replay } do
		report.cases.kv.neocloud = { kv_samples(1700000, 1000000), kv_samples(1700000, 1000000), kv_samples(1700000, 1000000) }
	end
	local outcome = decision(current, accepted, replay)
	t.assertEqual(outcome.status, "ratio")
	t.assertEqual(#outcome.problems, 1)
	t.assertIn("kv/put_ns", outcome.problems[1])
	-- between the bounds it passes with a warning
	for _, report in { accepted, current, replay } do
		report.cases.kv.neocloud = { kv_samples(1250000, 1000000), kv_samples(1250000, 1000000), kv_samples(1250000, 1000000) }
	end
	outcome = decision(current, accepted, replay)
	t.assertEqual(outcome.status, "pass")
	t.assertEqual(#outcome.ratio.warnings, 1)
end)

t.test("platform cpu or control change preserves correctness gate", function()
	local accepted, current = hosted_reports()
	current.environment.cpu_model = accepted.environment.cpu_model
	replace_first_two(current.cases.kv.openresty, kv_samples(1000000, 3000000))
	t.assertEqual(decision(current, accepted).status, "replay_required")
	current.cases.kv = nil
	t.assertEqual(decision(current, accepted).status, "invalid_sample")
end)

t.test("platform gate rejects wrong replay commit or host", function()
	local accepted, current, replay = hosted_reports()
	local wrong_commit = pylib.deepcopy(replay)
	wrong_commit.source = current.source
	t.assertEqual(decision(current, accepted, wrong_commit).status, "invalid_replay")
	replay.environment.cpu_model = accepted.environment.cpu_model
	t.assertEqual(decision(current, accepted, replay).status, "invalid_replay")
end)

t.test("platform replay uses the same job and control images", function()
	pylib.withTempDir(function(temporary)
		local candidate, replay = temporary .. "/candidate", temporary .. "/replay"
		local provenance = `openresty sha256:{string.rep("a", 64)}\npostgres sha256:{string.rep("b", 64)}\n`
		for _, directory in { candidate, replay } do
			pylib.mkdirs(directory)
			pylib.write(directory .. "/runner.txt", "run\n1\nmeasure\nrunner\n")
			pylib.write(directory .. "/provenance.txt", provenance)
		end
		verify_replay_host(candidate, replay)
		pylib.write(replay .. "/provenance.txt", (string.gsub(provenance, string.rep("b", 64), string.rep("c", 64))))
		t.assertRaises(function()
			verify_replay_host(candidate, replay)
		end, "control images")
		pylib.write(replay .. "/runner.txt", "run\n1\nmeasure\nanother-runner\n")
		t.assertRaises(function()
			verify_replay_host(candidate, replay)
		end, "same GitHub job")
	end)
end)

t.run()
