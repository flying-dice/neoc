from copy import deepcopy
import unittest

from grade_hosted import decision
from regression import APPS, grade, summarize


def evidence():
    samples = []
    for runtime in ("neocloud", "openresty"):
        for profile in ("clean", "noisy"):
            for seed in (1, 2, 3):
                metric = {"errors": 0, "total": 100, "latency": {"p(95)": 1, "p(99)": 2}}
                samples.append({
                    "runtime": runtime, "profile": profile, "seed": seed, "rate": 100,
                    "seconds": 10, "foreground_vus": 256, "noise_operation": "cpu",
                    "openresty_topology": "isolated", "noise_vus": 8 if profile == "noisy" else 0,
                    "dropped": 0, "foreground": {**metric, "total": 1000},
                    "neighbours": {**metric, "total": 900},
                    "noise": metric if profile == "noisy" else {"errors": 0, "total": 0, "latency": None},
                    "per_app": {app: deepcopy(metric) for app in APPS},
                })
    return {"schema": 1, "runner": {"profile": "test"}, "fixtures": {"load.js": "hash"},
            "operation": "cpu", "trials": samples}


class RegressionTests(unittest.TestCase):
    def test_reference_requires_complete_matched_trials(self):
        reference = evidence()
        self.assertEqual(grade(reference, reference), [])
        reference["trials"].pop()
        with self.assertRaisesRegex(ValueError, "matched"):
            summarize(reference)

    def test_a_drop_or_bad_response_rejects_calibration(self):
        for metric in ("dropped", "foreground", "noise"):
            trial_set = evidence()
            trial = next(row for row in trial_set["trials"] if row["profile"] == "noisy")
            if metric == "dropped":
                trial[metric] = 1
            else:
                trial[metric]["errors"] = 1
            with self.assertRaisesRegex(ValueError, "drops or invalid"):
                summarize(trial_set)

    def test_p95_p99_work_and_control_drift_are_gated(self):
        baseline = evidence()
        candidate = deepcopy(baseline)
        for trial in candidate["trials"]:
            if trial["runtime"] == "neocloud" and trial["profile"] == "noisy":
                app = trial["per_app"]["tenant01"]
                app["latency"] = {"p(95)": 10, "p(99)": 11}
                app["total"] = 75
                trial["per_app"]["tenant02"]["total"] = 125
                trial["noise"]["total"] = 65
            if trial["runtime"] == "openresty" and trial["profile"] == "noisy":
                trial["per_app"]["tenant10"]["latency"] = {"p(95)": 0.25, "p(99)": 0.5}
        failures = "\n".join(grade(candidate, baseline))
        for value in ("tenant01 p(95)", "tenant01 p(99)", "tenant01 completed", "noisy work",
                      "openresty noisy tenant10 p(99)"):
            self.assertIn(value, failures)

    def test_reference_requires_same_workload_and_runner(self):
        baseline = evidence()
        for field in ("runner", "fixtures", "operation"):
            current = deepcopy(baseline)
            current[field] = None
            self.assertIn(field, "\n".join(grade(current, baseline)))

    def test_replay_requires_matching_workloads_and_configuration(self):
        accepted, current, replay = hosted_evidence()
        outcome = decision(current, accepted)
        self.assertEqual(outcome["status"], "replay_required")
        self.assertEqual(outcome["replay_source"], accepted["source"])
        outcome = decision(current, accepted, replay)
        self.assertEqual(outcome["status"], "pass")
        self.assertTrue(outcome["historical"]["cpu_model_changed"])
        current["fixtures"] = {}
        self.assertEqual(decision(current, accepted)["status"], "incompatible")
        self.assertEqual(decision(current, accepted)["replay_source"], None)

    def test_replay_requires_the_accepted_source_and_current_job(self):
        accepted, current, replay = hosted_evidence()
        for field in ("source", "run", "attempt", "runner_image", "provenance"):
            wrong = deepcopy(replay)
            wrong[field] = "bad"
            self.assertEqual(decision(current, accepted, wrong)["status"], "invalid_replay", field)

    def test_control_drift_and_candidate_regressions_are_distinct(self):
        accepted, current, replay = hosted_evidence()
        for trial in current["trials"]:
            if trial["runtime"] == "neocloud":
                trial["per_app"]["tenant01"]["latency"]["p(99)"] = 25
        self.assertEqual(decision(current, accepted, replay)["status"], "regression")
        for trial in replay["trials"]:
            if trial["runtime"] == "openresty":
                trial["per_app"]["tenant01"]["latency"]["p(99)"] = 25
        self.assertEqual(decision(current, accepted, replay)["status"], "control_drift")

    def test_unchanged_cpu_with_drifting_openresty_also_requests_replay(self):
        accepted, current, _ = hosted_evidence()
        current["runner"] = accepted["runner"].copy()
        for trial in current["trials"]:
            if trial["runtime"] == "openresty":
                trial["per_app"]["tenant01"]["latency"]["p(99)"] = 25
        outcome = decision(current, accepted)
        self.assertFalse(outcome["historical"]["cpu_model_changed"])
        self.assertEqual(outcome["status"], "replay_required")

    def test_invalid_responses_cannot_be_replayed_away(self):
        accepted, current, _ = hosted_evidence()
        current["trials"][0]["dropped"] = 1
        outcome = decision(current, accepted)
        self.assertEqual(outcome["status"], "invalid_sample")
        self.assertIsNone(outcome["replay_source"])


def hosted_evidence():
    accepted = evidence()
    accepted["runner"] = {"profile": "github-hosted-ubuntu-24.04-x64-4cpu", "cpu_model": "old"}
    accepted["source"] = "a" * 40
    current = deepcopy(accepted)
    current.update(source="b" * 40, run="456", attempt="1", runner_image="runner",
                   provenance=[f"{name} sha256:{marker * 64}"
                               for name, marker in (("openresty", "1"), ("postgres", "2"), ("redis", "3"))])
    current["runner"]["cpu_model"] = "new"
    replay = deepcopy(current)
    replay["source"] = accepted["source"]
    return accepted, current, replay


if __name__ == "__main__":
    unittest.main()
