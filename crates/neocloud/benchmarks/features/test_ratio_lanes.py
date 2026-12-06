import unittest

import ratio_lanes
from ratio_lanes import ratio_gate


def cli_case(ratio, valid=True):
    return {"valid": valid, "median_ratio": ratio}


MANIFEST = {
    "gaps": {"neoc/008/11": {"kind": "paired-reference-lane"}, "neoc/1/1": {"kind": "documentation"}},
    "comparisons": {"cli-require": {"criteria": ["neoc/008/11"]}, "cli-args": {"criteria": ["neoc/1/1"]},
                    "platform-kv": {"criteria": ["neoc/008/11"]}},
}


class LaneRatioTests(unittest.TestCase):
    def test_the_gated_set_comes_from_the_criteria_the_inventory_ties_to_a_comparison(self):
        self.assertEqual(ratio_lanes.gated_comparisons(MANIFEST), {"cli-require", "platform-kv"})
        self.assertTrue({"platform-kv"} <= ratio_lanes.gated_comparisons())

    def test_only_criterion_workloads_can_fail_and_the_rest_are_reported(self):
        result = ratio_lanes.grade("cli", ratio_lanes.cli_ratios({"cases": {
            "cli-inline": cli_case(0.24), "cli-args": cli_case(1.8), "cli-require": cli_case(1.8),
            "cli-error": cli_case(None, valid=False)}}), MANIFEST)
        self.assertEqual([line.split(":")[0] for line in result["failures"]], ["cli-require"])
        self.assertEqual([line.split(":")[0] for line in result["over_limit"]], ["cli-args"])
        self.assertEqual(result["labels"]["cli-args"], "over 1.5x")
        self.assertEqual(result["labels"]["cli-error"], "not comparable")
        ok = ratio_lanes.grade("cli", {"cli-require": 1.3, "cli-args": 2.0}, MANIFEST)
        self.assertEqual((ok["failures"], len(ok["warnings"]), len(ok["over_limit"])), ([], 1, 1))

    def test_module_workloads_have_no_criterion_so_none_can_fail(self):
        result = ratio_lanes.grade("modules", {"json/encode": 4.0, "x/y": None}, MANIFEST)
        self.assertEqual(ratio_gate.problems(result), [])
        self.assertEqual(result["labels"]["json/encode"], "over 1.5x")

    def test_one_case_summary_is_graded_under_its_name(self):
        ratios = ratio_lanes.cli_ratios({"cases": {"cli-require": cli_case(1.0)}})
        self.assertEqual(ratios, {"cli-require": 1.0})

    def test_platform_metrics_use_the_median_round_ratio_and_skip_the_unaligned_cron(self):
        rounds = lambda put, get: [{"put_ns": put, "get_ns": get}] * 3
        ratios = ratio_lanes.platform_ratios({"cases": {
            "kv": {"neocloud": rounds(160, 100), "openresty": rounds(100, 100)},
            "cron": {"neocloud": [{"dispatch_and_commit_ns": 5}] * 3, "openresty": [{"dispatch_and_commit_ns": 1}] * 3}}})
        self.assertEqual(ratios, {"kv/get_ns": 1.0, "kv/put_ns": 1.6, "cron/dispatch_and_commit_ns": None})


if __name__ == "__main__":
    unittest.main()
