import unittest

import ratio_lanes


def cli_case(ratio, valid=True):
    return {"valid": valid, "median_ratio": ratio}


class LaneRatioTests(unittest.TestCase):
    def test_cli_cases_are_graded_by_their_paired_ratio_and_invalid_ones_are_not_comparable(self):
        result = ratio_lanes.grade("cli", ratio_lanes.cli_ratios({"cases": {
            "cli-inline": cli_case(0.24), "cli-args": cli_case(1.3), "cli-require": cli_case(1.8),
            "cli-error": cli_case(None, valid=False)}}))
        self.assertEqual((len(result["passed"]), len(result["warnings"]), len(result["failures"]),
                          len(result["not_comparable"])), (1, 1, 1, 1))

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
