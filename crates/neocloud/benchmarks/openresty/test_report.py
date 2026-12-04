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
    def run_report(self, candidate, runner=RUNNER):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            baseline = root / "baseline.json"
            baseline.write_text(json.dumps({"runner": RUNNER, "samples": REFERENCE}))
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
