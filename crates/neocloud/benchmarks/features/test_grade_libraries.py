import copy
import unittest

from grade_libraries import source_for_replay


def reference():
    workload = {"example": {"fixture": "same-input"}}
    profile = {"profile": "github-hosted-ubuntu-24.04-x64", "cpu_model": "cpu-A", "cpuset": "0,1"}
    return {
        "modules": {"source": "a" * 40, "control": {"recipe": "stable"}, "schema": 1, "rounds": 7,
                    "topology_profile": {"backends": "same"}, "cases": workload, "runner": profile},
        "cli": {"source": "a" * 40, "cases": workload.copy(), "environment": profile.copy()},
    }


class SameRunnerComparison(unittest.TestCase):
    def setUp(self):
        self.old = reference()
        self.new = copy.deepcopy(self.old)
        self.new["modules"]["source"] = "b" * 40
        self.problems = {"cli": [], "modules": []}

    def test_changed_cpu_replays_accepted_commit(self):
        self.new["modules"]["runner"]["cpu_model"] = "cpu-B"
        self.assertEqual(source_for_replay(self.new, self.old, self.problems), "a" * 40)

    def test_control_drift_can_replay_but_candidate_only_regression_fails_directly(self):
        self.problems["modules"] = ["a: neoc_ns_per_call increased 80%"]
        self.assertIsNone(source_for_replay(self.new, self.old, self.problems))
        self.problems["modules"].append("b: OpenResty control moved +30%")
        self.assertEqual(source_for_replay(self.new, self.old, self.problems), "a" * 40)

    def test_an_incompatible_fixture_or_allocation_needs_a_new_calibration(self):
        self.new["modules"]["runner"].update(cpu_model="cpu-B", cpuset="2,3")
        self.assertIsNone(source_for_replay(self.new, self.old, self.problems))
        self.new["modules"]["runner"]["cpuset"] = "0,1"
        self.new["modules"]["cases"]["example"]["fixture"] = "new-fixture"
        self.assertIsNone(source_for_replay(self.new, self.old, self.problems))
