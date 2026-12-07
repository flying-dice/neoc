"""Unit tests for scripts/affected.py over a small fake workspace: python3 -m unittest discover -s scripts"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import affected  # noqa: E402

ROOT = "/w"


def package(name, directory, deps=(), dev=(), build=()):
    dependencies = [{"name": d, "kind": None} for d in deps]
    dependencies += [{"name": d, "kind": "dev"} for d in dev]
    dependencies += [{"name": d, "kind": "build"} for d in build]
    dependencies.append({"name": "serde", "kind": None})  # third party: never an edge
    return {"name": name, "manifest_path": f"{ROOT}/{directory}/Cargo.toml", "dependencies": dependencies}


# core <- json <- vm <- neoc ; core <- cloud-domain <- neocloud ; neoc has a dev dependency on kit-support
METADATA = {
    "workspace_root": ROOT,
    "packages": [
        package("neoc-vm-core", "crates/neoc-vm-core"),
        package("neoc-vm-lib-json", "crates/neoc-vm-lib/json", deps=["neoc-vm-core"]),
        package("neoc-vm", "crates/neoc-vm", deps=["neoc-vm-lib-json", "neoc-vm-core"]),
        package("neoc-module", "crates/neoc-module"),
        package("neoc", "crates/neoc", deps=["neoc-vm"], dev=["neoc-module"]),
        package("neocloud-domain", "crates/neocloud/crates/domain", deps=["neoc-vm-core"]),
        package("neocloud", "crates/neocloud", deps=["neocloud-domain"], build=["neoc-abi"]),
        package("neoc-abi", "crates/neoc-abi"),
    ],
}
WS = affected.Workspace(METADATA)


def run(*files, full=None):
    return affected.select(WS, list(files), full)


class Selector(unittest.TestCase):
    def test_leaf_library_runs_itself_and_its_dependents_only(self):
        r = run("crates/neoc-vm-lib/json/src/lib.rs")
        self.assertEqual(r["packages"], ["neoc", "neoc-vm", "neoc-vm-lib-json"])
        self.assertTrue(r["neoc"] and not r["neocloud"] and not r["full"])

    def test_core_fans_out_through_every_dependent(self):
        r = run("crates/neoc-vm-core/src/lib.rs")
        self.assertEqual(r["packages"], sorted(set(WS.names) - {"neoc-module", "neoc-abi"}))
        self.assertTrue(r["neoc"] and r["neocloud"])

    def test_dev_and_build_dependencies_count(self):
        self.assertIn("neoc", run("crates/neoc-module/src/lib.rs")["packages"])  # dev
        self.assertIn("neocloud", run("crates/neoc-abi/build.rs")["packages"])  # build

    def test_deepest_package_owns_a_nested_file(self):
        r = run("crates/neocloud/crates/domain/src/lib.rs")
        self.assertEqual(r["packages"], ["neocloud", "neocloud-domain"])
        self.assertFalse(r["neoc"])

    def test_a_feature_file_selects_its_crate(self):
        self.assertEqual(run("crates/neoc-vm-lib/json/features/parse.feature")["packages"][0], "neoc")  # dependents too
        self.assertIn("neoc-vm-lib-json", run("crates/neoc-vm-lib/json/features/parse.feature")["packages"])

    def test_documentation_only(self):
        r = run("README.md", "crates/neoc/requirements/designs/a.md", "_docs/x/neoc.md", ".issues/README.md", ".issues/mlua/a.md")
        self.assertTrue(r["docs_only"] and not r["rust"] and not r["images"] and not r["spec_neoc"] and not r["full"])

    def test_a_change_to_the_log_of_lutes_bugs_runs_neocs_features(self):
        # feature files cite `.issues/lute/<file>.md`, and the features suite (neoc's test target) checks the file is there
        for path in (".issues/lute/a-bug.md", ".issues/lute/new-bug.md"):
            r = run(path)
            self.assertIn("neoc", r["packages"], path)
            self.assertTrue(r["rust"] and not r["docs_only"] and not r["full"], path)

    def test_a_readme_in_a_crate_selects_no_rust(self):
        self.assertFalse(run("crates/neoc-vm-lib/json/README.md")["rust"])

    def test_a_template_inside_a_crate_is_an_input_of_it(self):
        r = run("crates/neoc/templates/app/README.md")
        self.assertFalse(r["docs_only"])
        self.assertEqual(r["packages"], ["neoc"])

    def test_a_story_runs_the_matching_spec_and_the_bench_inventory(self):
        r = run("crates/neocloud/requirements/stories/001-x.md")
        self.assertTrue(r["spec_neocloud"] and r["bench"] and not r["spec_neoc"] and not r["docs_only"])
        self.assertTrue(run("crates/neoc/requirements/index.md")["spec_neoc"])

    def test_anything_under_examples_runs_both_specs(self):
        for path in ("examples/text_utils/a.luau", "examples/hash-tool/rust/src/lib.rs", "examples/greeter-app/README.md"):
            r = run(path)
            self.assertTrue(r["spec_neoc"] and r["spec_neocloud"], path)

    def test_native_fixture_runs_both_specs(self):
        r = run("crates/neoc-module/tests/fixture/src/lib.rs")
        self.assertTrue(r["spec_neoc"] and r["spec_neocloud"])

    def test_example_readme_is_test_input(self):
        r = run("examples/greeter-app/README.md")
        self.assertFalse(r["docs_only"])
        self.assertTrue(r["spec_neoc"])

    def test_console_only_selects_neocloud_and_not_neoc(self):
        r = run("crates/neocloud/console/src/App.svelte")
        self.assertTrue(r["console"] and r["neocloud"] and r["spec_neocloud"])
        self.assertFalse(r["neoc"] or r["spec_neoc"] or r["full"])

    def test_dockerfile_selects_images_and_spec_but_no_rust(self):
        r = run("Dockerfile")
        self.assertTrue(r["images"] and r["spec_neoc"] and not r["rust"])
        r = run("crates/neocloud/Dockerfile")
        self.assertTrue(r["images"] and r["spec_neocloud"] and not r["spec_neoc"] and not r["rust"])

    def test_benchmarks_only(self):
        r = run("crates/neocloud/benchmarks/openresty/run.sh")
        self.assertTrue(r["bench"] and not r["rust"] and not r["images"])

    def test_spec_harness_serves_both_suites_and_a_suite_only_its_own(self):
        self.assertTrue(run("spec/harness/runner.py")["spec_neoc"] and run("spec/harness/runner.py")["spec_neocloud"])
        r = run("spec/neoc/test_020_run_an_inline_snippet.py")
        self.assertTrue(r["spec_neoc"] and not r["spec_neocloud"] and not r["rust"])

    def test_module_kit(self):
        r = run("tooling/module-kit/neoc-kit")
        self.assertTrue(r["kit"] and r["images"] and not r["rust"])
        self.assertTrue(run("crates/neoc-module/src/lib.rs")["kit"])

    def test_shared_roots_run_everything(self):
        for path in ["Cargo.lock", "Cargo.toml", "rust-toolchain.toml", "deny.toml", ".cargo/config.toml",
                     ".github/workflows/ci.yml", ".github/actions/affected/action.yml", "scripts/affected.py"]:
            r = run("README.md", path)
            self.assertTrue(r["full"], path)
            self.assertEqual(r["packages"], sorted(WS.names))

    def test_unclassified_path_runs_everything(self):
        self.assertTrue(run("mystery/file.bin")["full"])

    def test_manifest_change_selects_deny(self):
        self.assertTrue(run("crates/neoc-vm-core/Cargo.toml")["deps"])
        self.assertFalse(run("crates/neoc-vm-core/src/lib.rs")["deps"])

    def test_forced_full_and_empty_diff(self):
        self.assertTrue(run(full="nightly")["full"])
        r = run()
        self.assertFalse(r["full"] or r["rust"] or r["docs_only"])

    def test_windows_list_leaves_out_neocloud(self):
        r = run("crates/neoc-vm-core/src/lib.rs")
        self.assertNotIn("neocloud", r["packages_no_neocloud"])
        self.assertIn("neoc", r["packages_no_neocloud"])

    def test_cargo_args(self):
        r = run("crates/neoc-vm-lib/json/src/lib.rs")
        self.assertEqual(r["cargo_args"], "-p neoc -p neoc-vm -p neoc-vm-lib-json")
        r = run("crates/neoc-vm-core/src/lib.rs")
        self.assertIn("-p neocloud-domain", r["cargo_args"])
        self.assertNotIn("neocloud", r["cargo_args_no_neocloud"])
        self.assertEqual(run("crates/neocloud/crates/domain/src/lib.rs")["cargo_args_no_neocloud"], "")  # nothing, never bare cargo
        self.assertEqual(run("README.md")["cargo_args"], "")
        full = run(full="x")
        self.assertEqual(full["cargo_args"], "--workspace")
        self.assertEqual(full["cargo_args_no_neocloud"], "--workspace --exclude neocloud --exclude neocloud-domain")

    def test_the_lute_scoreboard_runs_when_neoc_or_its_own_files_change(self):
        for path in ("crates/neoc-vm-core/src/luau_require.rs", "crates/neoc-vm-lib/json/src/lib.rs", "crates/neoc/src/main.rs"):
            self.assertTrue(run(path)["lute"], path)
        for path in ("scripts/lute-tests.luau", "scripts/lute-tests.check.luau", "scripts/lute-tests.floor",
                     "scripts/lute-tests.fixtures/tests/std/pass.test.luau", "scripts/lute.sh", "scripts/lute.ps1"):
            r = run(path)
            self.assertTrue(r["lute"] and not r["full"], path)
            self.assertEqual(r["packages"], ["neoc"], path)  # the job that runs it builds the binary
        self.assertFalse(run("crates/neocloud/crates/domain/src/lib.rs")["lute"])
        self.assertFalse(run("README.md")["lute"])
        self.assertTrue(run(full="nightly")["lute"])

    def test_inert_script_runs_nothing(self):
        for path in ("scripts/install.sh", "scripts/lute-coverage.sh", "scripts/lute-coverage.check.sh",
                     "scripts/lute.check.sh", "scripts/lockfiles.py", "scripts/test_lockfiles.py",
                     "scripts/features/lockfiles.feature", "scripts/features/steps/lockfiles_steps.py"):
            r = run(path)
            self.assertFalse(r["rust"] or r["full"] or r["images"] or r["lute"], path)

    def test_the_selectors_own_spec_is_still_full(self):
        for path in ("scripts/features/affected.feature", "scripts/features/steps/affected_steps.py",
                     "scripts/features/environment.py"):
            self.assertTrue(run(path)["full"], path)

    def test_unknown_base_is_full(self):
        self.assertIsNone(affected.git_files("0" * 40, "HEAD", False))
        self.assertIsNone(affected.git_files("deadbeef" * 5, "HEAD", False))

    def test_github_output_lines(self):
        lines = affected.as_github(run("crates/neoc-vm-core/src/lib.rs"))
        self.assertIn("full=false", lines)
        self.assertTrue(any(line.startswith("packages=neoc ") for line in lines))


if __name__ == "__main__":
    unittest.main()
