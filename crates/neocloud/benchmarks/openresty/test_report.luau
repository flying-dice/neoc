--!nonstrict
-- The reference check must catch NeoCloud regressions and report its control.
--   scripts/lute.sh run crates/neocloud/benchmarks/openresty/test_report.luau

local pylib = require("../../../neoc/benchmarks/lib/pylib")
local t = require("../../../neoc/benchmarks/lib/unittest")
local process = require("@lute/process")

local HERE = pylib.dirname(pylib.resolve(process.args[1]))
local RUNNER = "bench-machine"
local REFERENCE = pylib.readJson(pylib.join(HERE, "reference-arm64-m5.json")).samples

local function lute(args)
	local argv = { process.execPath(), "run", pylib.join(HERE, "report.luau") }
	for _, a in args do
		table.insert(argv, a)
	end
	return pylib.run(argv)
end

local function withTemp(body)
	return pylib.withTempDir(body)
end

local function copy(value)
	return pylib.deepcopy(value)
end

--- dict(sample, key=value) for each sample.
local function withField(samples, key, value)
	local out = {}
	for _, sample in samples do
		local c = table.clone(sample)
		c[key] = value
		table.insert(out, c)
	end
	return pylib.array(out)
end

local function hostedVerdict(candidate, sameRunner, controlImage)
	controlImage = controlImage or "shared-control"
	return withTemp(function(root)
		local identity = {
			"GitHub Actions run https://example.test/run/1 (attempt 1)",
			"Model name: Shared CPU",
			"cpuset worker=0,1 load=2",
			"postgres:17-alpine@sha256:digest",
		}
		local function provenance(image, source)
			local list = table.clone(identity)
			table.insert(list, "OpenResty image ID " .. image)
			table.insert(list, "source revision " .. string.rep(source, 40))
			return pylib.array(list)
		end
		local baseline = pylib.join(root, "baseline.json")
		pylib.write(baseline, pylib.dumps({ runner = RUNNER, samples = REFERENCE, provenance = provenance("shared-control", "a") }))
		local current = pylib.join(root, "candidate.json")
		pylib.write(current, pylib.dumps({ runner = RUNNER, samples = candidate, provenance = provenance(controlImage, "b") }))
		local verdict = pylib.join(root, "verdict.json")
		local args = {
			current, "--baseline", baseline, "--runner", RUNNER, "--tolerance", "0.15",
			"--dynamo-p99-tolerance", "0.30", "--verdict", verdict,
		}
		if sameRunner then
			table.insert(args, "--same-runner")
		end
		local result = lute(args)
		return { result, pylib.readJson(verdict) }
	end)
end

local function runReport(candidate, runner, reference)
	runner = runner or RUNNER
	reference = reference or REFERENCE
	return withTemp(function(root)
		local baseline = pylib.join(root, "baseline.json")
		pylib.write(baseline, pylib.dumps({ runner = RUNNER, samples = reference }))
		local results = pylib.join(root, "candidate.json")
		pylib.write(results, pylib.dumps({ samples = candidate }))
		return lute({
			results, "--baseline", baseline, "--runner", runner, "--tolerance", "0.15",
			"--dynamo-p99-tolerance", "0.30",
		})
	end)
end

local function mutate(samples, runtime, mode, change)
	local candidate = copy(samples)
	for _, trial in candidate do
		if trial.runtime == runtime and trial.mode == mode then
			change(trial)
		end
	end
	return candidate
end

t.test("test_different_http_concurrency_needs_its_own_calibration", function()
	local result = runReport(withField(REFERENCE, "http_concurrency", 8))
	t.assertNotEqual(result.code, 0)
	t.assertIn("no baseline with matching workload parameters", result.stderr)
end)

t.test("test_selective_openresty_projection_needs_its_own_calibration", function()
	local result = runReport(withField(REFERENCE, "openresty_json_mode", "select"))
	t.assertNotEqual(result.code, 0)
	t.assertIn("no baseline with matching workload parameters", result.stderr)
end)

t.test("test_full_neo_projection_needs_its_own_calibration", function()
	local result = runReport(withField(REFERENCE, "neo_json_mode", "full"))
	t.assertNotEqual(result.code, 0)
	t.assertIn("no baseline with matching workload parameters", result.stderr)
end)

t.test("test_matching_baseline_and_control_are_reported", function()
	local result = runReport(REFERENCE)
	t.assertEqual(result.code, 0, result.stderr)
	t.assertIn("openresty rate mixed", result.stdout)
	t.assertIn("vs baseline +0.0% req/s", result.stdout)
end)

t.test("test_dynamo_p99_can_fail_with_unchanged_p95", function()
	local candidate = mutate(REFERENCE, "neocloud", "rate", function(trial)
		trial.per_case.dynamo["p(99)"] *= 1.5
	end)
	local result = runReport(candidate)
	t.assertNotEqual(result.code, 0)
	t.assertIn("dynamo p99 exceeded tolerance", result.stderr)
	t.assertNotIn("dynamo p95 exceeded tolerance", result.stderr)
end)

t.test("test_different_runner_requires_calibration", function()
	local result = runReport(REFERENCE, "another-machine")
	t.assertNotEqual(result.code, 0)
	t.assertIn("Run calibration on it first", result.stderr)
end)

t.test("test_neo_fixed_concurrency_throughput_regression_fails", function()
	local candidate = mutate(REFERENCE, "neocloud", "concurrency", function(trial)
		trial.successful_rps *= 0.8
	end)
	local result = runReport(candidate)
	t.assertNotEqual(result.code, 0)
	t.assertIn("successful throughput fell below tolerance", result.stderr)
end)

t.test("test_openresty_slowdown_is_reported_without_grading_its_latency", function()
	local candidate = mutate(REFERENCE, "openresty", "rate", function(trial)
		trial.latency["p(95)"] *= 2
	end)
	local result = runReport(candidate)
	t.assertEqual(result.code, 0, result.stderr)
	t.assertIn("+100.0% p95", result.stdout)
	t.assertIn("OpenResty overall p95 drift exceeded tolerance", result.stdout)
end)

t.test("test_missing_control_group_fails", function()
	local candidate = {}
	for _, trial in REFERENCE do
		if not (trial.runtime == "openresty" and trial.mode == "concurrency") then
			table.insert(candidate, trial)
		end
	end
	local result = runReport(pylib.array(candidate))
	t.assertNotEqual(result.code, 0)
	t.assertIn("openresty concurrency: missing trial group", result.stderr)
end)

t.test("test_missing_repetition_fails", function()
	local rest = {}
	for i = 2, #REFERENCE do
		table.insert(rest, REFERENCE[i])
	end
	local result = runReport(pylib.array(rest))
	t.assertNotEqual(result.code, 0)
	t.assertIn("expected 3 trials, found 2", result.stderr)
end)

t.test("test_route_missing_from_all_repetitions_fails", function()
	local candidate = mutate(REFERENCE, "neocloud", "rate", function(trial)
		trial.per_case.dynamo = pylib.null
	end)
	local result = runReport(candidate)
	t.assertNotEqual(result.code, 0)
	t.assertIn("route coverage differs, missing ['dynamo']", result.stderr)
end)

t.test("test_relative_tail_loss_fails_when_neo_latency_is_unchanged", function()
	local candidate = mutate(REFERENCE, "openresty", "rate", function(trial)
		trial.latency["p(95)"] *= 0.5
	end)
	local result = runReport(candidate)
	t.assertNotEqual(result.code, 0)
	t.assertIn("overall p95 relative to OpenResty exceeded tolerance", result.stderr)
	t.assertNotIn("overall p95 exceeded tolerance", result.stderr)
end)

t.test("test_relative_throughput_loss_fails_when_neo_throughput_is_unchanged", function()
	local candidate = mutate(REFERENCE, "openresty", "concurrency", function(trial)
		trial.successful_rps *= 1.3
	end)
	local result = runReport(candidate)
	t.assertNotEqual(result.code, 0)
	t.assertIn("throughput relative to OpenResty fell below tolerance", result.stderr)
	t.assertNotIn("successful throughput fell below tolerance", result.stderr)
end)

t.test("test_sub_millisecond_jitter_does_not_fail_the_check", function()
	local reference = mutate(REFERENCE, "neocloud", "rate", function(trial)
		trial.latency["p(95)"] = 0.1
	end)
	local candidate = mutate(reference, "neocloud", "rate", function(trial)
		trial.latency["p(95)"] += 0.05
	end)
	local result = runReport(candidate, nil, reference)
	t.assertEqual(result.code, 0, result.stderr)
end)

t.test("test_historical_control_drift_requests_replay", function()
	local candidate = mutate(REFERENCE, "openresty", "rate", function(trial)
		trial.latency["p(95)"] *= 2
	end)
	local out = hostedVerdict(candidate)
	local result, verdict = out[1], out[2]
	t.assertNotEqual(result.code, 0)
	t.assertEqual(verdict.status, "replay-required")
	t.assertEqual(verdict.reference_source, string.rep("a", 40))
	t.assertEqual(#verdict.performance_regressions, 0)
	out = hostedVerdict(candidate, true)
	result, verdict = out[1], out[2]
	t.assertNotEqual(result.code, 0)
	t.assertEqual(verdict.status, "unresolved-control-drift")
end)

t.test("test_same_runner_replay_calibrates_the_candidate_outcome", function()
	local out = hostedVerdict(REFERENCE, true)
	local result, verdict = out[1], out[2]
	t.assertEqual(result.code, 0, result.stderr)
	t.assertEqual(verdict.status, "passed-same-runner")
	local candidate = mutate(REFERENCE, "neocloud", "concurrency", function(trial)
		trial.successful_rps *= 0.8
	end)
	out = hostedVerdict(candidate, true)
	result, verdict = out[1], out[2]
	t.assertNotEqual(result.code, 0)
	t.assertEqual(verdict.status, "validated-candidate-slowdown")
	t.assertEqual(#verdict.control_drift, 0)
end)

t.test("test_same_runner_replay_requires_the_same_control_image", function()
	local out = hostedVerdict(REFERENCE, true, "other-control")
	local result, verdict = out[1], out[2]
	t.assertNotEqual(result.code, 0)
	t.assertEqual(verdict.status, "invalid-evidence")
	t.assertIn("same-runner control mismatch for OpenResty image ID", verdict.evidence_errors)
end)

t.test("test_dropped_arrivals_fail_the_calibration", function()
	withTemp(function(root)
		local candidate = copy(REFERENCE[1])
		candidate.mode = "rate"
		candidate.dropped = 1
		pylib.write(pylib.join(root, "neocloud-rate-1.json"), pylib.dumps(candidate))
		local snapshot = pylib.join(root, "baseline.json")
		local result = lute({ root, "--snapshot", snapshot })
		t.assertNotEqual(result.code, 0)
		t.assertIn("dropped arrivals", result.stderr)
		t.assertTrue(pylib.isFile(snapshot))
	end)
end)

t.test("test_snapshot_keeps_hosted_runner_and_runtime_provenance", function()
	withTemp(function(root)
		pylib.write(pylib.join(root, "neocloud-concurrency-1.json"), pylib.dumps(REFERENCE[1]))
		pylib.write(pylib.join(root, "provenance.txt"), "source revision x\n")
		pylib.write(pylib.join(root, "runner.txt"), "GitHub Actions run y\n")
		local snapshot = pylib.join(root, "baseline.json")
		local result = lute({ root, "--snapshot", snapshot, "--runner", "hosted" })
		t.assertEqual(result.code, 0, result.stderr)
		t.assertEqual(pylib.readJson(snapshot), {
			runner = "hosted",
			samples = pylib.array({ REFERENCE[1] }),
			provenance = pylib.array({ "source revision x", "GitHub Actions run y" }),
		})
	end)
end)

t.run()
