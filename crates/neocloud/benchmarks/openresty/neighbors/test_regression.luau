--!nonstrict
--   scripts/lute.sh run crates/neocloud/benchmarks/openresty/neighbors/test_regression.luau

local pylib = require("../../../../neoc/benchmarks/lib/pylib")
local t = require("../../../../neoc/benchmarks/lib/unittest")
local grade_hosted = require("./grade_hosted")
local regression = require("./regression")
local report = require("./report")

local APPS = report.APPS
local decision = grade_hosted.decision
local grade, summarize = regression.grade, regression.summarize

local function copy(v)
	return pylib.deepcopy(v)
end

local function evidence()
	local samples = {}
	for _, runtime in { "neocloud", "openresty" } do
		for _, profile in { "clean", "noisy" } do
			for _, seed in { 1, 2, 3 } do
				local function metric()
					return { errors = 0, total = 100, latency = { ["p(95)"] = 1, ["p(99)"] = 2 } }
				end
				local foreground = metric()
				foreground.total = 1000
				local neighbours = metric()
				neighbours.total = 900
				local per_app = {}
				for _, app in APPS do
					per_app[app] = metric()
				end
				table.insert(samples, {
					runtime = runtime, profile = profile, seed = seed, rate = 100, seconds = 10,
					foreground_vus = 256, noise_operation = "cpu", openresty_topology = "isolated",
					noise_vus = if profile == "noisy" then 8 else 0, dropped = 0,
					foreground = foreground, neighbours = neighbours,
					noise = if profile == "noisy" then metric() else { errors = 0, total = 0, latency = pylib.null },
					per_app = per_app,
				})
			end
		end
	end
	return {
		schema = 1, runner = { profile = "test" }, fixtures = { ["load.js"] = "hash" }, operation = "cpu",
		trials = pylib.array(samples),
	}
end

local function hostedEvidence()
	local accepted = evidence()
	accepted.runner = { profile = "github-hosted-ubuntu-24.04-x64-4cpu", cpu_model = "old" }
	accepted.source = string.rep("a", 40)
	local current = copy(accepted)
	current.source = string.rep("b", 40)
	current.run = "456"
	current.attempt = "1"
	current.runner_image = "runner"
	local provenance = {}
	for _, pair in { { "openresty", "1" }, { "postgres", "2" }, { "redis", "3" } } do
		table.insert(provenance, `{pair[1]} sha256:{string.rep(pair[2], 64)}`)
	end
	current.provenance = pylib.array(provenance)
	current.runner.cpu_model = "new"
	local replay = copy(current)
	replay.source = accepted.source
	return accepted, current, replay
end

local function joined(list)
	return table.concat(list, "\n")
end

t.test("test_reference_requires_complete_matched_trials", function()
	local reference = evidence()
	t.assertEqual(#grade(reference, reference), 0)
	table.remove(reference.trials)
	t.assertRaises(function()
		summarize(reference)
	end, "matched")
end)

t.test("test_a_drop_or_bad_response_rejects_calibration", function()
	for _, metric in { "dropped", "foreground", "noise" } do
		local trial_set = evidence()
		local trial
		for _, row in trial_set.trials do
			if row.profile == "noisy" then
				trial = row
				break
			end
		end
		if metric == "dropped" then
			trial[metric] = 1
		else
			trial[metric].errors = 1
		end
		t.assertRaises(function()
			summarize(trial_set)
		end, "drops or invalid")
	end
end)

t.test("test_p95_p99_work_and_control_drift_are_gated", function()
	local baseline = evidence()
	local candidate = copy(baseline)
	for _, trial in candidate.trials do
		if trial.runtime == "neocloud" and trial.profile == "noisy" then
			local app = trial.per_app.tenant01
			app.latency = { ["p(95)"] = 10, ["p(99)"] = 11 }
			app.total = 75
			trial.per_app.tenant02.total = 125
			trial.noise.total = 65
		end
		if trial.runtime == "openresty" and trial.profile == "noisy" then
			trial.per_app.tenant10.latency = { ["p(95)"] = 0.25, ["p(99)"] = 0.5 }
		end
	end
	local failures = joined(grade(candidate, baseline))
	for _, value in { "tenant01 p(95)", "tenant01 p(99)", "tenant01 completed", "noisy work", "openresty noisy tenant10 p(99)" } do
		t.assertIn(value, failures)
	end
end)

t.test("test_reference_requires_same_workload_and_runner", function()
	local baseline = evidence()
	for _, field in { "runner", "fixtures", "operation" } do
		local current = copy(baseline)
		current[field] = pylib.null
		t.assertIn(field, joined(grade(current, baseline)))
	end
end)

t.test("test_replay_requires_matching_workloads_and_configuration", function()
	local accepted, current, replay = hostedEvidence()
	local outcome = decision(current, accepted)
	t.assertEqual(outcome.status, "replay_required")
	t.assertEqual(outcome.replay_source, accepted.source)
	outcome = decision(current, accepted, replay)
	t.assertEqual(outcome.status, "pass")
	t.assertTrue(outcome.historical.cpu_model_changed)
	current.fixtures = {}
	t.assertEqual(decision(current, accepted).status, "incompatible")
	t.assertIsNone(decision(current, accepted).replay_source)
end)

t.test("test_replay_requires_the_accepted_source_and_current_job", function()
	local accepted, current, replay = hostedEvidence()
	for _, field in { "source", "run", "attempt", "runner_image", "provenance" } do
		local wrong = copy(replay)
		wrong[field] = "bad"
		t.assertEqual(decision(current, accepted, wrong).status, "invalid_replay", field)
	end
end)

t.test("test_control_drift_and_candidate_regressions_are_distinct", function()
	local accepted, current, replay = hostedEvidence()
	for _, trial in current.trials do
		if trial.runtime == "neocloud" then
			trial.per_app.tenant01.latency["p(99)"] = 25
		end
	end
	t.assertEqual(decision(current, accepted, replay).status, "regression")
	for _, trial in replay.trials do
		if trial.runtime == "openresty" then
			trial.per_app.tenant01.latency["p(99)"] = 25
		end
	end
	t.assertEqual(decision(current, accepted, replay).status, "control_drift")
end)

t.test("test_unchanged_cpu_with_drifting_openresty_also_requests_replay", function()
	local accepted, current, _ = hostedEvidence()
	current.runner = table.clone(accepted.runner)
	for _, trial in current.trials do
		if trial.runtime == "openresty" then
			trial.per_app.tenant01.latency["p(99)"] = 25
		end
	end
	local outcome = decision(current, accepted)
	t.assertFalse(outcome.historical.cpu_model_changed)
	t.assertEqual(outcome.status, "replay_required")
end)

t.test("test_invalid_responses_cannot_be_replayed_away", function()
	local accepted, current, _ = hostedEvidence()
	current.trials[1].dropped = 1
	local outcome = decision(current, accepted)
	t.assertEqual(outcome.status, "invalid_sample")
	t.assertIsNone(outcome.replay_source)
end)

t.run()
