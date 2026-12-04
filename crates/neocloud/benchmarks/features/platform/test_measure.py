"""Check the platform gate's required workload and timing evidence."""
from copy import deepcopy
import unittest

from measure import grade, valid_report


class GateTests(unittest.TestCase):
    def setUp(self):
        self.report = {
            "schema": 1, "environment": {"runner": "test"}, "selection": ["cron", "kv"], "rounds": 3, "errors": {},
            "cases": {
                "cron": {"neocloud": [{"dispatch_and_commit_ns": 2}] * 3, "openresty": [{"dispatch_and_commit_ns": 1}] * 3},
                "kv": {
                    "neocloud": [{"put_ns": 2_000_000, "get_ns": 1_000_000}] * 3,
                    "openresty": [{"put_ns": 1_000_000, "get_ns": 1_000_000}] * 3,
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
        candidate["cases"]["kv"]["neocloud"][0]["put_ns"] = 4_000_000
        candidate["cases"]["kv"]["openresty"][0]["get_ns"] = 3_000_000
        problems = grade(self.report, candidate, 0.15)
        self.assertEqual(len(problems), 2)
        self.assertTrue(any("kv/neocloud/put_ns" in problem for problem in problems))
        self.assertTrue(any("kv/openresty/get_ns" in problem for problem in problems))


if __name__ == "__main__":
    unittest.main()
