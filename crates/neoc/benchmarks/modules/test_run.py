import json
import subprocess
import sys
import unittest
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from run import HERE, calibrate, decision, gain_pct, inventory, registrations, trial, write_driver


class DriverTests(unittest.TestCase):
    def test_regular_fixtures_keep_their_original_driver_bytes(self):
        measure = (HERE / "measure.luau").read_text()
        with TemporaryDirectory() as folder:
            for fixture in (HERE / "cases").glob("*.luau"):
                source = fixture.read_text()
                if source.startswith("-- benchmark-cleanup\n"):
                    continue
                module = "@neoc/" + fixture.stem.split("-", 1)[1]
                driver = write_driver(Path(folder), module).read_bytes()
                self.assertEqual(driver, f"local function make_cases()\n{source}\nend\n{measure}".encode(), module)


class InventoryTests(unittest.TestCase):
    def test_registrations_are_the_modules_the_paired_matrix_accounts_for(self):
        manifest = json.loads((HERE.parent / "openresty" / "module_cases.json").read_text())
        accounted = {row["module"] for row in manifest["cases"]} | {row["module"] for row in manifest["gaps"]}
        found = registrations()
        self.assertEqual(len(found), 44)
        self.assertEqual(found, accounted)

    def test_a_module_measured_under_its_former_name_counts_as_measured(self):
        with redirect_stdout(StringIO()) as listing:
            inventory(pending=False)
        rows = dict(line.split("\t") for line in listing.getvalue().splitlines())
        self.assertEqual(rows["@neoc/json"], "measured")
        self.assertEqual(rows["@neoc/fs"], "measured")
        self.assertTrue(all(name.startswith("@neoc/") for name in rows), rows)


class TrialTests(unittest.TestCase):
    def benchmark_process(self, diagnostic, exit_code=0):
        child = f"import sys; print('12345'); sys.stderr.write({diagnostic!r}); sys.exit({exit_code})"
        with TemporaryDirectory() as folder, patch("run.command", return_value=[sys.executable, "-c", child]):
            return trial(Path("neoc"), Path(folder) / "driver.luau", "@neoc/example", 1, 1, [])

    def test_success_with_a_rust_panic_is_rejected(self):
        for thread in ("'worker'", "'tokio-rt-worker' (42)"):
            with self.subTest(thread=thread):
                panic = f"\nthread {thread} panicked at src/main.rs:2:3:\nworker failed\n"
                with redirect_stderr(StringIO()) as stderr, self.assertRaisesRegex(ValueError, "Rust panic"):
                    self.benchmark_process(panic)
                self.assertEqual(stderr.getvalue(), panic)

    def test_normal_diagnostic_is_forwarded_without_rejecting_timing(self):
        diagnostic = "warning: using a fallback\n"
        with redirect_stderr(StringIO()) as stderr:
            self.assertEqual(self.benchmark_process(diagnostic), "12345")
        self.assertEqual(stderr.getvalue(), diagnostic)

    def test_nonzero_exit_retains_status_and_diagnostics(self):
        diagnostic = "could not finish\n"
        with redirect_stderr(StringIO()) as stderr, self.assertRaises(subprocess.CalledProcessError) as raised:
            self.benchmark_process(diagnostic, exit_code=7)
        self.assertEqual(raised.exception.returncode, 7)
        self.assertEqual(raised.exception.stdout, "12345\n")
        self.assertEqual(raised.exception.stderr, diagnostic)
        self.assertEqual(stderr.getvalue(), diagnostic)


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
