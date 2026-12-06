"""Check the platform gate's required workload and timing evidence."""
from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from grade_hosted import compare_platform, decision, verify_replay_host
from measure import SAMPLES_PER_TRIAL, grade, valid_report


def kv_samples(put, get):
    values = {"put_ns": put, "get_ns": get}
    return {**values, "operations": [values.copy() for _ in range(SAMPLES_PER_TRIAL["kv"])]}


class GateTests(unittest.TestCase):
    def setUp(self):
        self.report = {
            "schema": 1, "environment": {"runner": "test"}, "selection": ["cron", "kv"], "rounds": 3, "errors": {},
            "cases": {
                "cron": {"neocloud": [{"dispatch_and_commit_ns": 2}] * 3, "openresty": [{"dispatch_and_commit_ns": 1}] * 3},
                "kv": {
                    "neocloud": [kv_samples(1_050_000, 1_000_000) for _ in range(3)],
                    "openresty": [kv_samples(1_000_000, 1_000_000) for _ in range(3)],
                },
            },
        }

    def test_gate_rejects_missing_case(self):
        candidate = deepcopy(self.report)
        del candidate["cases"]["cron"]
        self.assertFalse(valid_report(candidate))
        self.assertEqual(grade(self.report, candidate, 0.15), ["Incomplete or failed platform samples"])

    def test_gate_rejects_unpaired_samples(self):
        candidate = deepcopy(self.report)
        candidate["cases"]["kv"]["openresty"].pop()
        self.assertFalse(valid_report(candidate))

    def test_gate_checks_neo_time_and_control_drift(self):
        candidate = deepcopy(self.report)
        self.assertEqual(grade(self.report, candidate, 0.15), [])
        candidate["cases"]["kv"]["neocloud"][:2] = [kv_samples(4_000_000, 1_000_000)] * 2
        candidate["cases"]["kv"]["openresty"][:2] = [kv_samples(1_000_000, 3_000_000)] * 2
        problems = grade(self.report, candidate, 0.15)
        self.assertEqual(len(problems), 2)
        self.assertTrue(any("kv/neocloud/put_ns" in problem for problem in problems))
        self.assertTrue(any("kv/openresty/get_ns" in problem for problem in problems))

    def test_platform_replay_after_cpu_change_requires_unchanged_fixtures(self):
        accepted, current, replay = self.hosted_reports()
        self.assertTrue(compare_platform(current, accepted)["cpu_model_changed"])
        self.assertEqual(decision(current, accepted)["status"], "replay_required")
        self.assertEqual(decision(current, accepted, replay)["status"], "pass")
        current["environment"]["fixture"] = "other"
        self.assertEqual(decision(current, accepted)["status"], "incompatible")

    def test_platform_gate_separates_control_drift_and_candidate_regression(self):
        accepted, current, replay = self.hosted_reports()
        current["cases"]["kv"]["neocloud"][:2] = [kv_samples(5_000_000, 1_000_000)] * 2
        self.assertEqual(decision(current, accepted, replay)["status"], "regression")
        replay["cases"]["kv"]["openresty"][:2] = [kv_samples(1_000_000, 3_000_000)] * 2
        self.assertEqual(decision(current, accepted, replay)["status"], "control_drift")

    def test_platform_gate_grades_the_ratio_to_the_reference_apart_from_the_self_baseline(self):
        accepted, current, replay = self.hosted_reports()
        self.assertEqual(decision(current, accepted, replay)["ratio"]["warnings"], [])
        # a candidate that is slower than OpenResty by more than 1.5x fails even when it matches its own baseline
        for report in (accepted, current, replay):
            report["cases"]["kv"]["neocloud"] = [kv_samples(1_700_000, 1_000_000) for _ in range(3)]
        outcome = decision(current, accepted, replay)
        self.assertEqual(outcome["status"], "ratio")
        self.assertEqual(len(outcome["problems"]), 1)
        self.assertIn("kv/put_ns", outcome["problems"][0])
        # between the bounds it passes with a warning
        for report in (accepted, current, replay):
            report["cases"]["kv"]["neocloud"] = [kv_samples(1_250_000, 1_000_000) for _ in range(3)]
        outcome = decision(current, accepted, replay)
        self.assertEqual(outcome["status"], "pass")
        self.assertEqual(len(outcome["ratio"]["warnings"]), 1)

    def test_platform_cpu_or_control_change_preserves_correctness_gate(self):
        accepted, current, _ = self.hosted_reports()
        current["environment"]["cpu_model"] = accepted["environment"]["cpu_model"]
        current["cases"]["kv"]["openresty"][:2] = [kv_samples(1_000_000, 3_000_000)] * 2
        self.assertEqual(decision(current, accepted)["status"], "replay_required")
        current["cases"].pop("kv")
        self.assertEqual(decision(current, accepted)["status"], "invalid_sample")

    def test_platform_gate_rejects_wrong_replay_commit_or_host(self):
        accepted, current, replay = self.hosted_reports()
        wrong_commit = deepcopy(replay)
        wrong_commit["source"] = current["source"]
        self.assertEqual(decision(current, accepted, wrong_commit)["status"], "invalid_replay")
        replay["environment"]["cpu_model"] = accepted["environment"]["cpu_model"]
        self.assertEqual(decision(current, accepted, replay)["status"], "invalid_replay")

    def test_platform_replay_uses_the_same_job_and_control_images(self):
        with TemporaryDirectory() as temporary:
            candidate, replay = (Path(temporary) / name for name in ("candidate", "replay"))
            provenance = f"openresty sha256:{'a' * 64}\npostgres sha256:{'b' * 64}\n"
            for directory in (candidate, replay):
                directory.mkdir()
                (directory / "runner.txt").write_text("run\n1\nmeasure\nrunner\n")
                (directory / "provenance.txt").write_text(provenance)
            verify_replay_host(candidate, replay)
            (replay / "provenance.txt").write_text(provenance.replace("b" * 64, "c" * 64))
            with self.assertRaisesRegex(ValueError, "control images"):
                verify_replay_host(candidate, replay)
            (replay / "runner.txt").write_text("run\n1\nmeasure\nanother-runner\n")
            with self.assertRaisesRegex(ValueError, "same GitHub job"):
                verify_replay_host(candidate, replay)

    def hosted_reports(self):
        accepted = deepcopy(self.report)
        accepted.update(source="a" * 40, environment={
            "runner": "github-hosted-ubuntu-24.04-x64", "cpu_model": "old", "fixture": "fixed",
        })
        current = deepcopy(accepted)
        current["source"] = "b" * 40
        current["environment"]["cpu_model"] = "new"
        replay = deepcopy(current)
        replay["source"] = accepted["source"]
        return accepted, current, replay


if __name__ == "__main__":
    unittest.main()
