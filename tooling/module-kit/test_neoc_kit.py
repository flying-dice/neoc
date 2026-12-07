"""Tests of the kit's own logic that need no image: the `lute` reference kind and doctor's name rules.

    python3 -m unittest discover -s tooling/module-kit -p 'test_*.py'

(Python 3.11 or newer, as the kit itself: it reads TOML with tomllib.) smoke.sh runs them inside the image too.
Lute and neoc are stood in for by small shell scripts, so nothing here builds or downloads anything.
"""

import contextlib
import importlib.machinery
import importlib.util
import io
import json
import os
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

HERE = Path(__file__).resolve().parent


def load_kit():
    loader = importlib.machinery.SourceFileLoader("neoc_kit", str(HERE / "neoc-kit"))
    spec = importlib.util.spec_from_loader("neoc_kit", loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


kit = load_kit()


def program(path, output, exit_code=0):
    """An executable shell script that prints `output` and exits with `exit_code`, whatever it is run with."""
    path.write_text("#!/bin/sh\ncat <<'EOF'\n" + output + "\nEOF\nexit " + str(exit_code) + "\n")
    path.chmod(0o755)
    return path


def lines(**operations):
    """What the harness prints for operations given as name=(seconds, check)."""
    return "\n".join(f"time {name} {seconds}\ncheck {name} {check}" for name, (seconds, check) in operations.items())


class Module:
    """A throwaway module folder: bench/kit.toml and what it names."""

    def __init__(self, test, kit_toml, files=None):
        self.root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        test.addCleanup(lambda: __import__("shutil").rmtree(self.root, ignore_errors=True))
        self.dir = self.root / "bench"
        self.dir.mkdir()
        if "[[reference]]" not in kit_toml:   # the kit reads at least one reference
            kit_toml += '[[reference]]\nname = "cjson"\nkind = "openresty"\n'
        (self.dir / "kit.toml").write_text(kit_toml)
        for name, text in (files or {}).items():
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text)

    def config(self):
        return kit.Config(self.dir / "kit.toml")


MODULE = '[module]\nname = "{name}"\npath = ".."\n{extra}\n'
LUTE_REFERENCE = '[[reference]]\nname = "lute-json"\nkind = "lute"\n{extra}\n'


class ReservedNames(unittest.TestCase):
    def test_a_name_is_reserved_in_any_spelling(self):
        for name in ("neoc", "@neoc", "@neoc/json", "lute", "@lute/fs", "std", "@std/json", "batteries", "STD", "@Lute"):
            self.assertIsNotNone(kit.reserved(name), name)
        for name in ("simd_json", "neoc_json", "stdlib", "lutes", "acme_std", "@simd_json"):
            self.assertIsNone(kit.reserved(name), name)

    def findings(self, kit_toml, files=None):
        return kit.check_names(Module(self, kit_toml, files).config())

    def test_a_clean_module_has_no_findings(self):
        self.assertEqual(self.findings(MODULE.format(name="simd_json", extra='allow = []')), [])

    def test_each_reserved_module_name_is_refused_with_the_reason_and_a_fix(self):
        for name in ("neoc", "lute", "std", "batteries"):
            found = self.findings(MODULE.format(name=name, extra=""))
            self.assertEqual(len(found), 1, name)
            rule, text = found[0]
            self.assertEqual(rule, "names")
            self.assertIn(f"reserved namespace @{name}", text)
            self.assertIn("@neoc, @lute, @std, @batteries", text)
            self.assertIn(f"acme_{name}", text)

    def test_a_module_name_with_an_at_sign_is_refused(self):
        found = self.findings(MODULE.format(name="@simd_json", extra=""))
        self.assertEqual(len(found), 1)
        self.assertIn("without an @", found[0][1])
        self.assertIn("'simd_json'", found[0][1])

    def test_a_reserved_alias_in_kit_toml_is_refused(self):
        found = self.findings(MODULE.format(name="simd_json", extra='alias = "std"'))
        self.assertEqual(len(found), 1)
        self.assertIn("[module] alias", found[0][1])
        self.assertIn("@std", found[0][1])

    def test_a_reserved_alias_in_a_luaurc_is_refused_even_with_comments_and_trailing_commas(self):
        luaurc = '// aliases\n{\n  "aliases": {\n    "simd_json": "./native/simd_json",\n    "lute": "./vendor/lute", // no\n  },\n}\n'
        found = self.findings(MODULE.format(name="simd_json", extra=""), {".luaurc": luaurc})
        self.assertEqual(len(found), 1)
        self.assertIn(".luaurc", found[0][1])
        self.assertIn("alias 'lute'", found[0][1])
        self.assertIn("@simd_json", found[0][1])

    def test_a_luaurc_that_does_not_read_is_ignored(self):
        self.assertEqual(self.findings(MODULE.format(name="simd_json", extra=""), {".luaurc": "{ not json"}), [])

    def test_a_grant_starting_with_an_at_sign_is_refused(self):
        found = self.findings(MODULE.format(name="simd_json", extra="")
                              + '[bench]\nallow = ["@simd_json", "std:fs", "@std/json"]\n')
        self.assertEqual([text.split("has ")[1].split(":")[0] for _, text in found], ["'@simd_json'", "'@std/json'"])
        for _, text in found:
            self.assertIn("never an alias", text)
            self.assertIn("decision 033", text)
        self.assertIn("use 'simd_json'", found[0][1])
        self.assertIn("the library's own name, not the require path", found[1][1])

    def test_every_finding_is_reported_at_once(self):
        found = self.findings(MODULE.format(name="neoc", extra='alias = "@std"') + '[bench]\nallow = ["@neoc"]\n')
        self.assertEqual(len(found), 3)


class Doctor(unittest.TestCase):
    def doctor(self, kit_toml, strict=False):
        cfg = Module(self, kit_toml).config()
        stub = SimpleNamespace(report=lambda: {}, describe=lambda: "kit")
        with mock.patch.object(kit, "kit", return_value=stub), contextlib.redirect_stdout(io.StringIO()):
            with mock.patch.object(kit, "check_pins") as pins:
                try:
                    return kit.doctor(cfg, strict), pins
                except kit.Drift as drift:
                    return drift, pins

    def test_a_reserved_name_refuses_before_anything_else_is_checked(self):
        for strict in (False, True):
            drift, pins = self.doctor(MODULE.format(name="lute", extra=""), strict)
            self.assertIsInstance(drift, kit.Drift)
            self.assertIn("1 name(s) refused", str(drift))
            self.assertIn("reserved namespace @lute", str(drift))
            pins.assert_not_called()

    def test_an_at_grant_refuses_without_strict(self):
        drift, _ = self.doctor(MODULE.format(name="simd_json", extra="") + '[bench]\nallow = ["@simd_json"]\n')
        self.assertIsInstance(drift, kit.Drift)
        self.assertIn("never an alias", str(drift))

    def test_main_exits_2_on_a_reserved_name(self):
        module = Module(self, MODULE.format(name="std", extra=""))
        stub = SimpleNamespace(report=lambda: {}, describe=lambda: "kit")
        argv = ["neoc-kit", "--config", str(module.dir / "kit.toml"), "doctor"]
        with mock.patch.object(kit, "kit", return_value=stub), mock.patch.object(kit.sys, "argv", argv), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()) as err:
            code = kit.main()
        self.assertEqual(code, 2)
        self.assertIn("reserved namespace @std", err.getvalue())


class LuteBinary(unittest.TestCase):
    def setUp(self):
        self.module = Module(self, MODULE.format(name="m", extra="") + LUTE_REFERENCE.format(extra=""),
                             {"bench/bench.lute.luau": "-- lute side\n"})
        self.cfg = self.module.config()
        self.ref = self.cfg.references[0]
        self.lute = program(self.module.root / "lute", "1.0.0")
        env = mock.patch.dict(os.environ)
        env.start()
        self.addCleanup(env.stop)
        os.environ.pop("LUTE", None)
        kit._LUTE_VERSIONS.clear()

    def test_no_lute_named_is_a_clear_refusal(self):
        with self.assertRaises(kit.Drift) as raised:
            kit.lute_binary(self.cfg, self.ref)
        self.assertIn("set LUTE=/path/to/lute", str(raised.exception))
        self.assertIn('lute = "path"', str(raised.exception))

    def test_the_environment_names_the_binary(self):
        os.environ["LUTE"] = str(self.lute)
        self.assertEqual(kit.lute_binary(self.cfg, self.ref), str(self.lute.resolve()))

    def test_kit_toml_names_the_binary_relative_to_itself_and_the_environment_wins(self):
        other = program(self.module.root / "other-lute", "1.0.0")
        self.cfg.bench["lute"] = "../lute"
        self.assertEqual(kit.lute_binary(self.cfg, self.ref), str(self.lute.resolve()))
        self.ref["lute"] = "../other-lute"
        self.assertEqual(kit.lute_binary(self.cfg, self.ref), str(other.resolve()))
        os.environ["LUTE"] = str(self.lute)
        self.assertEqual(kit.lute_binary(self.cfg, self.ref), str(self.lute.resolve()))

    def test_a_missing_file_is_refused_naming_where_it_came_from(self):
        os.environ["LUTE"] = str(self.module.root / "nowhere")
        with self.assertRaises(kit.Drift) as raised:
            kit.lute_binary(self.cfg, self.ref)
        self.assertIn("LUTE names", str(raised.exception))
        self.assertIn("not an executable file", str(raised.exception))
        del os.environ["LUTE"]
        self.cfg.bench["lute"] = "nowhere"
        with self.assertRaises(kit.Drift) as raised:
            kit.lute_binary(self.cfg, self.ref)
        self.assertIn("lute in kit.toml names", str(raised.exception))

    def test_a_file_that_is_not_executable_is_refused(self):
        self.lute.chmod(0o644)
        os.environ["LUTE"] = str(self.lute)
        with self.assertRaises(kit.Drift):
            kit.lute_binary(self.cfg, self.ref)

    def test_only_the_pinned_release_is_accepted(self):
        for version in ("0.9.0", "1.0.1", ""):
            kit._LUTE_VERSIONS.clear()
            program(self.lute, version)
            os.environ["LUTE"] = str(self.lute)
            with self.assertRaises(kit.Drift) as raised:
                kit.lute_binary(self.cfg, self.ref)
            self.assertIn(f"not the pinned Lute {kit.LUTE_VERSION}", str(raised.exception))

    def test_a_binary_that_fails_its_version_is_refused(self):
        program(self.lute, "1.0.0", exit_code=3)
        os.environ["LUTE"] = str(self.lute)
        with self.assertRaises(kit.Drift):
            kit.lute_binary(self.cfg, self.ref)

    def test_the_script_defaults_to_the_bench_scripts_name_and_must_exist(self):
        self.assertEqual(kit.lute_script(self.cfg, self.ref), "bench.lute.luau")
        self.ref["script"] = "other.luau"
        with self.assertRaises(kit.Drift) as raised:
            kit.lute_script(self.cfg, self.ref)
        self.assertIn("other.luau", str(raised.exception))
        self.assertIn("@std, @batteries, @lute/*", str(raised.exception))

    def test_a_lute_reference_needs_no_environment_and_an_unknown_kind_lists_the_kinds(self):
        self.assertEqual(kit.build_reference(self.cfg, self.ref), {})
        with self.assertRaises(SystemExit) as raised:
            kit.build_reference(self.cfg, dict(name="x", kind="go"))
        self.assertIn("openresty, lua, lute", str(raised.exception))

    def test_the_side_runs_the_script_on_lute_with_the_options(self):
        os.environ["LUTE"] = str(self.lute)
        sides = kit.commands(self.cfg, {"neoc": {}, "lute-json": {}}, ["only=op"])
        command, env = sides["lute-json"]
        self.assertEqual(command, [str(self.lute.resolve()), "run", "bench.lute.luau", "only=op"])
        self.assertEqual(env, {})
        self.assertEqual(sides["neoc"][0][0], kit.NEOC)

    def test_an_openresty_reference_still_runs_on_luajit(self):
        module = Module(self, MODULE.format(name="m", extra="") + '[[reference]]\nname = "cjson"\nkind = "openresty"\n')
        cfg = module.config()
        command, _ = kit.commands(cfg, {"neoc": {}, "cjson": kit.build_reference(cfg, cfg.references[0])}, [])["cjson"]
        self.assertEqual(command, [kit.LUAJIT, "bench.lua"])

    def test_build_refuses_a_missing_lute_before_building_the_module(self):
        with mock.patch.object(kit, "build_module") as built:
            with self.assertRaises(kit.Drift):
                kit.build(self.cfg)
        built.assert_not_called()


class LuteBench(unittest.TestCase):
    """`bench` against a Lute reference, with stand-ins for neoc and Lute that print the harness's lines."""

    def run_bench(self, neoc_out, lute_out, kit_toml_extra="", lute_version="1.0.0"):
        module = Module(self, MODULE.format(name="m", extra="") + "[bench]\nmax_ratio = 1.5\nwarn_ratio = 1.1\ntrials = 2\n"
                        + LUTE_REFERENCE.format(extra=kit_toml_extra),
                        {"bench/bench.lua": "-- neoc side\n", "bench/bench.lute.luau": "-- lute side\n"})
        cfg = module.config()
        neoc = program(module.root / "neoc", neoc_out)
        lute = program(module.root / "lute", lute_out)
        # the stand-in Lute prints its output for `run`, and its version for --version
        lute.write_text(f'#!/bin/sh\n[ "$1" = "--version" ] && {{ echo {lute_version}; exit 0; }}\ncat <<\'EOF\'\n'
                        f"{lute_out}\nEOF\n")
        env = mock.patch.dict(os.environ, {"LUTE": str(lute), "GITHUB_ACTIONS": "", "GITHUB_STEP_SUMMARY": ""})
        env.start()
        self.addCleanup(env.stop)
        kit._LUTE_VERSIONS.clear()
        stub = SimpleNamespace(report=lambda: {}, describe=lambda: "kit")
        args = SimpleNamespace(unconstrained=True, trials=2, cpu=None, memory=1 << 30)
        patches = [mock.patch.object(kit, "NEOC", str(neoc)), mock.patch.object(kit, "CACHE", module.root / "cache"),
                   mock.patch.object(kit, "KIT", HERE), mock.patch.object(kit, "kit", return_value=stub),
                   mock.patch.object(kit, "build_module", return_value={}),
                   mock.patch.object(kit, "environment", side_effect=lambda limits, lute=None: dict(
                       cpu="cpu", arch="a", kernel="k", docker_desktop=False, cgroup_cpu_max=None,
                       cgroup_memory_max=None, lute=lute, **limits))]
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)
        with contextlib.redirect_stdout(io.StringIO()) as out, contextlib.redirect_stderr(io.StringIO()) as err:
            code = kit.bench(cfg, args)
        report = json.loads((cfg.out / "bench.json").read_text())
        return code, report, out.getvalue(), err.getvalue()

    def test_a_module_as_fast_as_lute_passes(self):
        code, report, table, _ = self.run_bench(lines(op=(0.002, "same")), lines(op=(0.002, "same")))
        self.assertEqual(code, 0)
        entry = report["operations"]["op"]["lute-json"]
        self.assertEqual(entry["result"], "pass")
        self.assertEqual(report["environment"]["lute"], "1.0.0")
        self.assertIn("| op | lute-json |", table)
        self.assertIn("Lute 1.0.0", table)

    def test_a_module_slower_than_the_warning_ratio_warns_and_passes(self):
        code, report, _, err = self.run_bench(lines(op=(0.0013, "same")), lines(op=(0.001, "same")))
        self.assertEqual(code, 0)
        self.assertTrue(report["operations"]["op"]["lute-json"]["warned"])
        self.assertIn("warning: op against lute-json", err)

    def test_a_module_slower_than_max_ratio_fails(self):
        code, report, _, _ = self.run_bench(lines(op=(0.002, "same")), lines(op=(0.001, "same")))
        self.assertEqual(code, 1)
        self.assertEqual(report["operations"]["op"]["lute-json"]["result"], "FAIL: slower than 1.5×")

    def test_a_result_that_differs_from_lutes_fails(self):
        code, report, _, _ = self.run_bench(lines(op=(0.001, "mine")), lines(op=(0.001, "lutes")))
        self.assertEqual(code, 1)
        self.assertEqual(report["operations"]["op"]["lute-json"]["result"], "FAIL: results differ")

    def test_an_ungated_operation_is_reported_but_never_fails(self):
        code, report, _, _ = self.run_bench(lines(op=(0.002, "same")), lines(op=(0.001, "same")), "gate = []")
        self.assertEqual(code, 0)
        self.assertEqual(report["operations"]["op"]["lute-json"]["result"], "not gated: slower than 1.5×")

    def test_an_operation_lute_does_not_have_is_not_gated(self):
        code, report, _, _ = self.run_bench(lines(op=(0.002, "same")), "unsupported op")
        self.assertEqual(code, 0)
        self.assertEqual(report["operations"]["op"]["lute-json"]["result"], "n/a: not provided")

    def test_a_wrong_lute_version_refuses_the_bench(self):
        with self.assertRaises(kit.Drift):
            self.run_bench(lines(op=(0.001, "same")), lines(op=(0.001, "same")), lute_version="0.9.0")


if __name__ == "__main__":
    unittest.main()
