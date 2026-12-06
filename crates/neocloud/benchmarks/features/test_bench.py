"""Regression checks for feature receipts and the baseline gate."""
import hashlib
import json
from pathlib import Path
import os
import sys
from tempfile import TemporaryDirectory
import unittest

from bench import BUDGET_STEP, GHERKIN, aggregate, gherkin_items, grade, graded_platform, process, summarize, verify_evidence, workload_changes


class BaselineTests(unittest.TestCase):
    node = "neoc/test_example.py::test_example"
    call = {"criteria": [["neoc", "001", 1]], "outcome": "PASSED", "call_ns": 100}
    configuration = {"runner": "test"}

    def report(self, call=None):
        return aggregate([{self.node: call or self.call}] * 3, self.configuration)

    def test_coverage_rejects_altered_raw_evidence(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "neoc.json").write_bytes(b"snapshot")
            (root / "neoc.raw.json.gz").write_bytes(b"substituted")
            (root / "neoc.source.json").write_text(json.dumps({
                "snapshot_sha256": hashlib.sha256(b"snapshot").hexdigest(),
                "raw_sha256": hashlib.sha256(b"original trials").hexdigest(),
            }))
            with self.assertRaisesRegex(ValueError, "neoc.raw.json.gz"):
                verify_evidence(root)

    def test_gate_compares_the_workloads_both_runs_have_and_names_the_rest(self):
        second = "neoc/test_example.py::test_second"
        before = aggregate([{self.node: self.call, second: self.call}] * 3, self.configuration)
        slow = {**self.call, "call_ns": 10_000_000}
        # unchanged workload regressed, `second` was deleted, `fresh` is new
        after = aggregate([{self.node: slow, "neoc/test_example.py::fresh": self.call}] * 3, self.configuration)
        self.assertEqual(len(grade(before, after, 0.15, 5)), 1)
        self.assertEqual(workload_changes(before, after), (["neoc/test_example.py::fresh"], [second]))
        unchanged = aggregate([{self.node: self.call, "neoc/test_example.py::fresh": self.call}] * 3, self.configuration)
        self.assertEqual(grade(before, unchanged, 0.15, 5), [])

    def test_gate_with_no_workload_in_common_reports_every_change(self):
        before = self.report()
        after = aggregate([{"different::test": self.call}] * 3, self.configuration)
        problems = grade(before, after, 0.15, 5)
        self.assertEqual(len(problems), 1)
        self.assertIn("not comparable", problems[0])  # no comparison happened, so the gate must not pass
        self.assertEqual(workload_changes(before, after), (["different::test"], [self.node]))

    def test_gate_still_rejects_a_changed_mapping_of_a_shared_workload(self):
        new_call = {**self.call, "criteria": [["neoc", "001", 2]]}
        self.assertEqual(grade(self.report(), self.report(new_call), 0.15, 5), [f"{self.node}: requirement mapping changed"])

    def test_gate_detects_a_skipped_test_even_if_the_criterion_still_passes(self):
        second = "neoc/test_example.py::test_second"
        before = aggregate([{self.node: self.call, second: self.call}] * 3, self.configuration)
        skipped = {**self.call, "outcome": "SKIPPED", "call_ns": None}
        after = aggregate([{self.node: skipped, second: self.call}] * 3, self.configuration)
        self.assertIn(f"{self.node}: PASSED became SKIPPED", grade(before, after, 0.15, 5))

    def test_gate_applies_tolerance_and_noise_floor_to_call_median(self):
        before = self.report()
        after = self.report({**self.call, "call_ns": 119})
        self.assertEqual(grade(before, after, 0.15, 5), [])
        after = self.report({**self.call, "call_ns": 121})
        self.assertEqual(len(grade(before, after, 0.15, 5)), 1)

    def test_missing_call_receipt_fails_even_when_setup_passes(self):
        selection = {"items": [{"nodeid": self.node, "criteria": self.call["criteria"]}]}
        with TemporaryDirectory() as directory:
            path = Path(directory)
            rows = [{"nodeid": self.node, "phase": phase, "outcome": "PASSED", "duration_ns": 100}
                    for phase in ("setup", "teardown")]
            (path / "receipts.jsonl").write_text("\n".join(map(json.dumps, rows)), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Incomplete execution phases"):
                summarize(selection, path)

    def test_process_does_not_store_the_github_token_in_its_log(self):
        with TemporaryDirectory() as directory:
            folder = Path(directory)
            token = "synthetic-github-token"
            env = {**os.environ, "GITHUB_TOKEN": token}
            log = folder / "stdout.log"
            command = [sys.executable, "-c", "import os; print('Bearer ' + os.environ['GITHUB_TOKEN'])"]
            self.assertEqual(process(command, folder, env, log, stream=False), 0)
            self.assertEqual(log.read_text(encoding="utf-8"), "Bearer [redacted]\n")


class GherkinTests(unittest.TestCase):
    def test_console_scenarios_name_the_criteria_they_check(self):
        items = gherkin_items("neocloud", GHERKIN["neocloud"])
        self.assertTrue(items)
        criteria = {ref for item in items for ref in item["criteria"]}
        self.assertIn("neocloud/037/4", criteria)
        self.assertIn("neocloud/022/4", criteria)  # a scenario may also cover another story's criterion
        self.assertEqual(len({item["nodeid"] for item in items}), len(items))

    def test_neoc_scenarios_name_the_criteria_they_check(self):
        items = gherkin_items("neoc", GHERKIN["neoc"])
        criteria = {ref for item in items for ref in item["criteria"]}
        self.assertTrue({"neoc/001/1", "neoc/008/10", "neoc/021/5"} <= criteria)
        self.assertEqual(len({item["nodeid"] for item in items}), len(items))

    def test_a_budget_is_a_step_of_either_runner(self):
        for step in ("And assert responseTime < 100", "* eval within(started, 1473)", "And it finishes within 2442 ms"):
            self.assertTrue(BUDGET_STEP.search(step), step)
        for text in ("And match response.responseTime == 3", "Then it finishes", "When I run neoc run main.luau"):
            self.assertFalse(BUDGET_STEP.search(text), text)

    def test_a_scenario_with_a_duration_budget_is_timed_by_it(self):
        items = {item["nodeid"].split("::", 1)[1]: item for item in gherkin_items("neoc", GHERKIN["neoc"])}
        self.assertTrue(items["A script that uses only Luau runs with no permission and no prompt"]["budget"])
        self.assertTrue(all(item["budget"] for item in items.values()), [k for k, v in items.items() if not v["budget"]])


class PlatformRatioTests(unittest.TestCase):
    def run_case(self, case, report=None):
        with TemporaryDirectory() as directory:
            out = Path(directory)
            if report is not None:
                (out / "samples").mkdir()
                (out / "samples/baseline.json").write_text(json.dumps(report))
            return graded_platform(out, case), (out / "ratio.json").exists()

    @staticmethod
    def rounds(neocloud, openresty, metric):
        return {"neocloud": [{metric: neocloud}] * 3, "openresty": [{metric: openresty}] * 3}

    def test_cron_whose_only_metric_has_no_reference_does_not_fail(self):
        report = {"cases": {"cron": self.rounds(5, 1, "dispatch_and_commit_ns")}}
        self.assertEqual(self.run_case("platform-cron", report), (0, True))

    def test_a_gated_comparison_over_the_limit_fails_and_within_it_passes(self):
        slow = {"cases": {"kv": {"neocloud": [{"put_ns": 170, "get_ns": 100}] * 3,
                                 "openresty": [{"put_ns": 100, "get_ns": 100}] * 3}}}
        fast = {"cases": {"kv": {side: [{"put_ns": 100, "get_ns": 100}] * 3 for side in ("neocloud", "openresty")}}}
        self.assertEqual(self.run_case("platform-kv", slow)[0], 1)
        self.assertEqual(self.run_case("platform-kv", fast)[0], 0)

    def test_a_gated_comparison_that_wrote_no_report_fails(self):
        self.assertEqual(self.run_case("platform-kv"), (1, False))

    def test_an_ungated_comparison_without_a_report_is_not_graded(self):
        self.assertEqual(self.run_case("platform-cron"), (0, False))


if __name__ == "__main__":
    unittest.main()
