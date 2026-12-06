import os
import unittest
from unittest import mock

from ratio_gate import MAX_RATIO, WARN_RATIO, announce, bounds, grade_ratios, problems, ratio_of, verdict


class RatioGateTests(unittest.TestCase):
    def test_the_criterion_is_one_and_a_half_with_a_warning_at_one_point_one(self):
        self.assertEqual((MAX_RATIO, WARN_RATIO), (1.5, 1.1))
        self.assertEqual(bounds(), (1.5, 1.1))

    def test_under_the_warning_bound_passes(self):
        self.assertEqual(verdict(0.24), "pass")
        self.assertEqual(verdict(1.1), "pass")

    def test_between_the_bounds_warns(self):
        self.assertEqual(verdict(1.1001), "warn")
        self.assertEqual(verdict(1.25), "warn")
        self.assertEqual(verdict(1.5), "warn")

    def test_over_the_limit_fails(self):
        self.assertEqual(verdict(1.5001), "fail")
        self.assertEqual(verdict(1.62), "fail")

    def test_a_missing_reference_is_not_comparable(self):
        for neoc, reference in ((100, None), (None, 100), (100, 0), (0, 100), (100, "x"), (100, float("nan"))):
            self.assertIsNone(ratio_of(neoc, reference))
        self.assertEqual(verdict(None), "not comparable")
        self.assertEqual(verdict(float("inf")), "not comparable")
        self.assertEqual(ratio_of(150, 100), 1.5)

    def test_looser_bounds_are_refused_and_tighter_ones_apply(self):
        for config in ({"max_ratio": 2}, {"warn_ratio": 1.2}, {"max_ratio": 0}, {"max_ratio": "1.5"},
                       {"max_ratio": 1.2, "warn_ratio": 1.3}):
            with self.assertRaises(ValueError, msg=config):
                bounds(config)
        self.assertEqual(verdict(1.3, {"max_ratio": 1.2, "warn_ratio": 1.05}), "fail")
        self.assertEqual(verdict(1.08, {"warn_ratio": 1.05}), "warn")

    def test_gated_workloads_fail_the_lane_and_the_rest_are_only_reported(self):
        ratios = {"a": 0.9, "b": 1.2, "c": 1.7, "d": None, "e": 1.7, "f": None}
        result = grade_ratios(ratios, gated={"a", "b", "c", "d"})
        self.assertEqual(result["passed"], ["a"])
        self.assertTrue(result["warnings"][0].startswith("b:"))
        self.assertTrue(result["failures"][0].startswith("c:"))
        self.assertTrue(result["failures"][1].startswith("d:"), "a named criterion with no reference cannot be graded")
        self.assertEqual(len(result["failures"]), 2)
        self.assertTrue(result["over_limit"][0].startswith("e:"))
        self.assertEqual(len(result["not_comparable"]), 2)
        self.assertEqual(result["labels"], {"a": "pass", "b": "warn", "c": "over 1.5x", "d": "not comparable",
                                            "e": "over 1.5x", "f": "not comparable"})
        self.assertEqual(problems(result), result["failures"])

    def test_without_a_criterion_nothing_fails_but_everything_is_labelled(self):
        result = grade_ratios({"a": 1.2, "b": 3.0, "c": None}, gated=set())
        self.assertEqual(problems(result), [])
        self.assertEqual(result["labels"], {"a": "warn", "b": "over 1.5x", "c": "not comparable"})

    def test_by_default_every_workload_is_gated(self):
        self.assertEqual(len(problems(grade_ratios({"a": 1.7, "b": None}))), 2)

    def test_a_warning_is_an_actions_annotation_only_under_actions(self):
        lines = []
        result = grade_ratios({"kv": 1.3, "slow": 2.0}, gated={"kv"})
        with mock.patch.dict(os.environ, {"GITHUB_ACTIONS": "true"}):
            announce("platform", result, lines.append)
        self.assertTrue(lines[0].startswith("::warning "))
        self.assertEqual(len(lines), 2, "a reported over-limit workload is annotated too")
        lines.clear()
        with mock.patch.dict(os.environ, {"GITHUB_ACTIONS": ""}):
            announce("platform", result, lines.append)
        self.assertTrue(lines[0].startswith("warning: platform"))


if __name__ == "__main__":
    unittest.main()
