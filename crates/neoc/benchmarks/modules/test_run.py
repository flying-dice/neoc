import json
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from run import HERE, calibrate, decision, gain_pct, write_driver


class DriverTests(unittest.TestCase):
    def test_regular_fixtures_keep_their_original_driver_bytes(self):
        measure = (HERE / "measure.luau").read_text()
        with TemporaryDirectory() as folder:
            for fixture in (HERE / "cases").glob("*.luau"):
                source = fixture.read_text()
                if source.startswith("-- benchmark-cleanup\n"):
                    continue
                module = fixture.stem.replace("-", ":", 1)
                driver = write_driver(Path(folder), module).read_bytes()
                self.assertEqual(driver, f"local function make_cases()\n{source}\nend\n{measure}".encode(), module)


class ScoringTests(unittest.TestCase):
    def test_requires_magnitude_repeatability_and_a_healthy_guard(self):
        def score(gain, wins, guard):
            return decision({"target": {"gain_pct": gain, "faster_pairs": wins},
                             "guard": {"gain_pct": guard}}, control=False)
        self.assertEqual(score(5, 6, -5), "keep")
        self.assertEqual(score(4.999, 7, 0), "review")
        self.assertEqual(score(20, 5, 0), "review")
        self.assertEqual(score(60, 7, -5.001), "review")

    def test_exact_five_percent_guard_from_integer_clocks_is_accepted(self):
        self.assertEqual(gain_pct({"baseline": 100, "candidate": 105}), -5)
        self.assertEqual(gain_pct({"baseline": 100, "candidate": 95}), 5)

    def test_resource_bound_applies_during_calibration_as_well_as_scoring(self):
        counts = []
        def sample(count):
            counts.append(count)
            return count
        self.assertEqual(calibrate(sample, 20), 20)
        self.assertEqual(counts, [1, 8, 20])

    def test_slow_operations_can_use_longer_samples_on_both_builds(self):
        self.assertEqual(calibrate(lambda count: count * 400_000_000, 8, 2_000_000_000), 5)

    def test_control_checks_both_directions_and_every_case(self):
        for gain in (-6, 6):
            self.assertEqual(decision({"a": {"gain_pct": 0}, "b": {"gain_pct": gain}}, control=True), "noisy")

    def test_replay_archived_decisions_from_raw_timings(self):
        from statistics import median
        for path in (HERE / "results").glob("*/*.json"):
            report = json.loads(path.read_text())
            for module, row in report["modules"].items():
                scores = {}
                for name, case in row["cases"].items():
                    gains = [gain_pct(sample) for sample in case["pairs_ns"]]
                    self.assertEqual(len(gains), report["rounds"])
                    scores[name] = dict(gain_pct=median(gains), faster_pairs=sum(g > 0 for g in gains))
                self.assertEqual(decision(scores, control=report["control"]), row["decision"], (path, module))
