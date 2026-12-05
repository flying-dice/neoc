"""The reference check must catch NeoCloud regressions and report its control."""

from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest


HERE = Path(__file__).resolve().parent
RUNNER = "bench-machine"
REFERENCE = json.loads((HERE / "reference-arm64-m5.json").read_text())["samples"]


class RegressionCheck(unittest.TestCase):
    def hosted_verdict(self, candidate, *, same_runner=False, control_image="shared-control"):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            identity = ["GitHub Actions run https://example.test/run/1 (attempt 1)",
                        "Model name: Shared CPU", "cpuset worker=0,1 load=2",
                        "postgres:17-alpine@sha256:digest"]
            baseline = root / "baseline.json"
            baseline.write_text(json.dumps({"runner": RUNNER, "samples": REFERENCE, "provenance": [
                *identity, "OpenResty image ID shared-control", f"source revision {'a' * 40}",
            ]}))
            current = root / "candidate.json"
            current.write_text(json.dumps({"runner": RUNNER, "samples": candidate, "provenance": [
                *identity, f"OpenResty image ID {control_image}", f"source revision {'b' * 40}",
            ]}))
            verdict = root / "verdict.json"
            args = [sys.executable, str(HERE / "report.py"), str(current), "--baseline", str(baseline),
                    "--runner", RUNNER, "--tolerance", "0.15", "--dynamo-p99-tolerance", "0.30",
                    "--verdict", str(verdict)]
            if same_runner:
                args.append("--same-runner")
            result = subprocess.run(args, capture_output=True, text=True, check=False)
            return result, json.loads(verdict.read_text())

    def run_report(self, candidate, runner=RUNNER, reference=REFERENCE):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            baseline = root / "baseline.json"
            baseline.write_text(json.dumps({"runner": RUNNER, "samples": reference}))
            results = root / "candidate.json"
            results.write_text(json.dumps({"samples": candidate}))
            return subprocess.run(
                [sys.executable, str(HERE / "report.py"), str(results),
                 "--baseline", str(baseline), "--runner", runner, "--tolerance", "0.15",
                 "--dynamo-p99-tolerance", "0.30"],
                capture_output=True, text=True, check=False,
            )

    def test_different_http_concurrency_needs_its_own_calibration(self):
        candidate = [dict(sample, http_concurrency=8) for sample in REFERENCE]
        result = self.run_report(candidate)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no baseline with matching workload parameters", result.stderr)

    def test_selective_openresty_projection_needs_its_own_calibration(self):
        candidate = [dict(sample, openresty_json_mode="select") for sample in REFERENCE]
        result = self.run_report(candidate)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no baseline with matching workload parameters", result.stderr)

    def test_full_neo_projection_needs_its_own_calibration(self):
        candidate = [dict(sample, neo_json_mode="full") for sample in REFERENCE]
        result = self.run_report(candidate)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no baseline with matching workload parameters", result.stderr)

    def test_matching_baseline_and_control_are_reported(self):
        result = self.run_report(REFERENCE)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("openresty rate mixed", result.stdout)
        self.assertIn("vs baseline +0.0% req/s", result.stdout)

    def test_dynamo_p99_can_fail_with_unchanged_p95(self):
        candidate = deepcopy(REFERENCE)
        for trial in candidate:
            if trial["runtime"] == "neocloud" and trial["mode"] == "rate":
                trial["per_case"]["dynamo"]["p(99)"] *= 1.5
        result = self.run_report(candidate)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("dynamo p99 exceeded tolerance", result.stderr)
        self.assertNotIn("dynamo p95 exceeded tolerance", result.stderr)

    def test_different_runner_requires_calibration(self):
        result = self.run_report(REFERENCE, runner="another-machine")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Run calibration on it first", result.stderr)

    def test_neo_fixed_concurrency_throughput_regression_fails(self):
        candidate = deepcopy(REFERENCE)
        for trial in candidate:
            if trial["runtime"] == "neocloud" and trial["mode"] == "concurrency":
                trial["successful_rps"] *= 0.8
        result = self.run_report(candidate)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("successful throughput fell below tolerance", result.stderr)

    def test_openresty_slowdown_is_reported_without_grading_its_latency(self):
        candidate = deepcopy(REFERENCE)
        for trial in candidate:
            if trial["runtime"] == "openresty" and trial["mode"] == "rate":
                trial["latency"]["p(95)"] *= 2
        result = self.run_report(candidate)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("+100.0% p95", result.stdout)
        self.assertIn("OpenResty overall p95 drift exceeded tolerance", result.stdout)

    def test_missing_control_group_fails(self):
        candidate = [trial for trial in REFERENCE
                     if (trial["runtime"], trial["mode"]) != ("openresty", "concurrency")]
        result = self.run_report(candidate)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("openresty concurrency: missing trial group", result.stderr)

    def test_missing_repetition_fails(self):
        result = self.run_report(REFERENCE[1:])
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("expected 3 trials, found 2", result.stderr)

    def test_route_missing_from_all_repetitions_fails(self):
        candidate = deepcopy(REFERENCE)
        for trial in candidate:
            if trial["runtime"] == "neocloud" and trial["mode"] == "rate":
                trial["per_case"]["dynamo"] = None
        result = self.run_report(candidate)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("route coverage differs, missing ['dynamo']", result.stderr)

    def test_relative_tail_loss_fails_when_neo_latency_is_unchanged(self):
        candidate = deepcopy(REFERENCE)
        for trial in candidate:
            if trial["runtime"] == "openresty" and trial["mode"] == "rate":
                trial["latency"]["p(95)"] *= 0.5
        result = self.run_report(candidate)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("overall p95 relative to OpenResty exceeded tolerance", result.stderr)
        self.assertNotIn("overall p95 exceeded tolerance", result.stderr)

    def test_relative_throughput_loss_fails_when_neo_throughput_is_unchanged(self):
        candidate = deepcopy(REFERENCE)
        for trial in candidate:
            if trial["runtime"] == "openresty" and trial["mode"] == "concurrency":
                trial["successful_rps"] *= 1.3
        result = self.run_report(candidate)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("throughput relative to OpenResty fell below tolerance", result.stderr)
        self.assertNotIn("successful throughput fell below tolerance", result.stderr)

    def test_sub_millisecond_jitter_does_not_fail_the_check(self):
        reference = deepcopy(REFERENCE)
        for trial in reference:
            if trial["runtime"] == "neocloud" and trial["mode"] == "rate":
                trial["latency"]["p(95)"] = 0.1
        candidate = deepcopy(reference)
        for trial in candidate:
            if trial["runtime"] == "neocloud" and trial["mode"] == "rate":
                trial["latency"]["p(95)"] += 0.05
        result = self.run_report(candidate, reference=reference)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_historical_control_drift_requests_replay(self):
        candidate = deepcopy(REFERENCE)
        for trial in candidate:
            if trial["runtime"] == "openresty" and trial["mode"] == "rate":
                trial["latency"]["p(95)"] *= 2
        result, verdict = self.hosted_verdict(candidate)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(verdict["status"], "replay-required")
        self.assertEqual(verdict["reference_source"], "a" * 40)
        self.assertFalse(verdict["performance_regressions"])
        result, verdict = self.hosted_verdict(candidate, same_runner=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(verdict["status"], "unresolved-control-drift")

    def test_same_runner_replay_calibrates_the_candidate_outcome(self):
        result, verdict = self.hosted_verdict(REFERENCE, same_runner=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(verdict["status"], "passed-same-runner")
        candidate = deepcopy(REFERENCE)
        for trial in candidate:
            if trial["runtime"] == "neocloud" and trial["mode"] == "concurrency":
                trial["successful_rps"] *= 0.8
        result, verdict = self.hosted_verdict(candidate, same_runner=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(verdict["status"], "validated-candidate-slowdown")
        self.assertFalse(verdict["control_drift"])

    def test_same_runner_replay_requires_the_same_control_image(self):
        result, verdict = self.hosted_verdict(REFERENCE, same_runner=True, control_image="other-control")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(verdict["status"], "invalid-evidence")
        self.assertIn("same-runner control mismatch for OpenResty image ID", verdict["evidence_errors"])

    def test_dropped_arrivals_fail_the_calibration(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            candidate = deepcopy(REFERENCE[0])
            candidate["mode"] = "rate"
            candidate["dropped"] = 1
            (root / "neocloud-rate-1.json").write_text(json.dumps(candidate))
            snapshot = root / "baseline.json"
            result = subprocess.run(
                [sys.executable, str(HERE / "report.py"), str(root), "--snapshot", str(snapshot)],
                capture_output=True, text=True, check=False,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("dropped arrivals", result.stderr)
            self.assertTrue(snapshot.is_file())

    def test_snapshot_keeps_hosted_runner_and_runtime_provenance(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "neocloud-concurrency-1.json").write_text(json.dumps(REFERENCE[0]))
            (root / "provenance.txt").write_text("source revision x\n")
            (root / "runner.txt").write_text("GitHub Actions run y\n")
            snapshot = root / "baseline.json"
            subprocess.run(
                [sys.executable, str(HERE / "report.py"), str(root), "--snapshot", str(snapshot),
                 "--runner", "hosted"],
                capture_output=True, text=True, check=True,
            )
            self.assertEqual(json.loads(snapshot.read_text()), {
                "runner": "hosted", "samples": [REFERENCE[0]],
                "provenance": ["source revision x", "GitHub Actions run y"],
            })
