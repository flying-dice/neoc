from copy import deepcopy
import unittest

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


if __name__ == "__main__":
    unittest.main()
