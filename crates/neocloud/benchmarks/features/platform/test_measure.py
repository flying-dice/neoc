"""Check measure.py, the compose `measure` service's entrypoint (an image with Python and no Lute): the required
workload and timing evidence. grade_hosted.luau and measure.luau, its twin, are tested by test_measure.luau."""
from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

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


if __name__ == "__main__":
    unittest.main()
