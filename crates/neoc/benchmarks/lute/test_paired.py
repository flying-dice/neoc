"""Checks of the harness's own logic (no runtimes needed): `python3 -m unittest test_paired` from this folder."""
import json
import os
import tempfile
import unittest

import fixtures
import investigate
import paired


class PairedTests(unittest.TestCase):
    def test_rounds_alternate_which_runtime_goes_first(self):
        self.assertEqual([paired.order_for(i)[0] for i in range(4)], ["neoc", "lute", "neoc", "lute"])

    def test_workload_order_rotates_each_round(self):
        self.assertEqual(paired.rotated([1, 2, 3], 0), [1, 2, 3])
        self.assertEqual(paired.rotated([1, 2, 3], 1), [2, 3, 1])
        self.assertEqual(paired.rotated([1, 2, 3], 3), [1, 2, 3])
        self.assertEqual(paired.rotated([], 2), [])

    def test_the_ratio_is_the_median_of_the_paired_ratios(self):
        summary = paired.summarise({"neoc": [10, 30, 12], "lute": [10, 10, 10]})
        self.assertEqual(summary["pair_ratios"], [1.0, 3.0, 1.2])
        self.assertAlmostEqual(summary["ratio"], 1.2)
        self.assertEqual(summary["verdict"], "warn")
        self.assertEqual(summary["neoc_median_ns"], 12)

    def test_the_gate_is_the_kits(self):
        self.assertEqual(paired.summarise({"neoc": [11], "lute": [10]})["verdict"], "pass")
        self.assertEqual(paired.summarise({"neoc": [16], "lute": [10]})["verdict"], "fail")
        self.assertTrue(paired.summarise({"neoc": [9], "lute": [10]})["within_15_percent"])
        self.assertFalse(paired.summarise({"neoc": [8], "lute": [10]})["within_15_percent"])

    def test_json_output_is_compared_as_a_value_with_its_number_literals(self):
        self.assertTrue(paired.same_output(b'{"a": 1, "b": [2.5]}', b'{ "b": [2.5], "a": 1 }', "json"))
        self.assertFalse(paired.same_output(b'{"a": 1}', b'{"a": 1.0}', "json"))
        self.assertFalse(paired.same_output(b'{"a": 1}', b'not json', "json"))
        self.assertFalse(paired.same_output(b'{"a":1}', b'{"a": 1}', "bytes"))

    def test_a_json_number_is_not_the_string_of_its_digits(self):
        self.assertFalse(paired.same_output(b'{"id":42}', b'{"id":"42"}', "json"))
        self.assertFalse(paired.same_output(b'[1.5]', b'["1.5"]', "json"))
        self.assertTrue(paired.same_output(b'{"id":42,"n":"42"}', b'{"n":"42","id":42}', "json"))

    def test_an_unknown_case_is_refused_before_anything_runs(self):
        with tempfile.TemporaryDirectory() as out:
            report = os.path.join(out, "report.json")
            with self.assertRaises(SystemExit) as refused:
                paired.main(["run", "--neoc", "/no/neoc", "--lute", "/no/lute", "--out", report,
                             "--case", "json-deserialize-4k", "--case", "no-such-case"])
            self.assertNotEqual(refused.exception.code, 0)
            self.assertIn("no-such-case", str(refused.exception.code))
            self.assertFalse(os.path.exists(report))

    def test_known_cases_are_selected_in_manifest_order(self):
        manifest = {"workloads": [{"id": "a"}, {"id": "b"}, {"id": "c"}]}
        self.assertEqual([w["id"] for w in paired.select(manifest, ["c", "a"])], ["a", "c"])
        self.assertEqual([w["id"] for w in paired.select(manifest, None)], ["a", "b", "c"])

    def test_the_driver_line_is_parsed_and_its_absence_is_an_error(self):
        self.assertEqual(paired.parse_elapsed(b"noise\nELAPSED_NS 1500 ITERS 3\n"), (1500, 3))
        with self.assertRaises(paired.WorkloadError):
            paired.parse_elapsed(b"nothing here")

    def test_each_runtime_runs_the_same_script_and_arguments(self):
        workload = {"kind": "warm", "script": "w.luau", "iters": 5, "warm": 1, "args": {"doc": "d.json"}}
        args = paired.script_args(workload, "time")
        self.assertEqual(args, ["mode=time", "iters=5", "warm=1", "doc=d.json"])
        self.assertEqual(paired.command("neoc", "neoc", "w.luau", args)[-4:], args)
        self.assertEqual(paired.command("lute", "lute", "w.luau", args), ["lute", "run", "w.luau", *args])
        self.assertEqual(paired.script_args(workload, "check")[:3], ["mode=check", "iters=1", "warm=0"])
        self.assertEqual(paired.script_args({"kind": "process"}, "time"), [])

    def test_the_manifest_names_a_script_for_every_measured_workload(self):
        manifest = paired.load_manifest()
        ids = [w["id"] for w in manifest["workloads"]]
        self.assertEqual(len(ids), len(set(ids)))
        for workload in manifest["workloads"]:
            if workload["kind"] != "placeholder":
                self.assertTrue(os.path.exists(os.path.join(paired.HERE, "workloads", workload["script"])), workload)

    def test_fixtures_are_deterministic_and_sized(self):
        with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as two:
            self.assertEqual(fixtures.write(one), fixtures.write(two))
            small = os.path.getsize(os.path.join(one, "doc-4k.json"))
            large = os.path.getsize(os.path.join(one, "doc-512k.json"))
            self.assertTrue(4096 <= small < 4096 + 2048, small)
            self.assertTrue(524288 <= large < 524288 + 2048, large)
            with open(os.path.join(one, "doc-4k.json"), encoding="utf-8") as handle:
                json.load(handle)
            modules = [name for name in fixtures.write(one) if name.startswith("tree/") and name != "tree/root.luau"]
            self.assertEqual(len(modules), 50)

    def test_a_runtime_name_used_twice_is_refused_before_anything_runs(self):
        with tempfile.TemporaryDirectory() as out:
            report = os.path.join(out, "report.json")
            with self.assertRaises(SystemExit) as refused:
                investigate.main(["--runtime", "lute=lute:/no/a", "--runtime", "lute=lute:/no/b", "--out", report])
            self.assertIn("lute", str(refused.exception.code))
            self.assertFalse(os.path.exists(report))
        investigate.reject_duplicates([investigate.parse_runtime("a=lute:/x"), investigate.parse_runtime("b=lute:/x")])

    def test_a_relative_runtime_path_is_made_absolute_once_and_a_bare_name_is_left_for_the_path(self):
        explicit = investigate.parse_runtime("lute=lute:./build/release/lute")
        self.assertEqual(explicit["path"], os.path.abspath("./build/release/lute"))
        self.assertTrue(os.path.isabs(explicit["path"]))
        self.assertEqual(investigate.parse_runtime("lute=lute:lute")["path"], "lute")
        self.assertEqual(investigate.parse_runtime("n=neoc:/opt/neoc")["path"], "/opt/neoc")


if __name__ == "__main__":
    unittest.main()
