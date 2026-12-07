"""Unit tests for scripts/lockfiles.py: python3 -m unittest discover -s scripts"""

import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import lockfiles  # noqa: E402

DEPENDENCIES = {"neoc-module": "0.3.0", "neoc-abi": "0.3.0"}


def lock(*packages):
    """A Cargo.lock: (name, version) for a path package, (name, version, source) for any other."""
    text = "version = 4\n"
    for name, version, *source in packages:
        text += f'\n[[package]]\nname = "{name}"\nversion = "{version}"\n'
        if source:
            text += f'source = "{source[0]}"\n'
    return text


REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
CURRENT = lock(("fast_hash", "0.1.0"), ("neoc-abi", "0.3.0"), ("neoc-module", "0.3.0"), ("mlua", "0.11.4", REGISTRY))
STALE = lock(("fast_hash", "0.1.0"), ("neoc-abi", "0.3.0"), ("neoc-module", "0.2.0"))


class Rules(unittest.TestCase):
    def test_a_path_package_is_one_without_a_source(self):
        self.assertEqual(lockfiles.path_packages(CURRENT),
                         {"fast_hash": ["0.1.0"], "neoc-abi": ["0.3.0"], "neoc-module": ["0.3.0"]})

    def test_a_current_lockfile_is_not_stale(self):
        self.assertEqual(lockfiles.stale("examples/fast_hash/Cargo.lock", CURRENT, DEPENDENCIES), [])

    def test_a_stale_lockfile_is_named_with_the_versions_and_the_fix(self):
        [message] = lockfiles.stale("examples/fast_hash/Cargo.lock", STALE, DEPENDENCIES)
        self.assertTrue(message.startswith("examples/fast_hash/Cargo.lock: records neoc-module 0.2.0"), message)
        self.assertIn("the workspace is at 0.3.0", message)
        self.assertIn("cargo update --workspace --manifest-path examples/fast_hash/Cargo.toml", message)

    def test_a_dependency_the_lockfile_lacks_is_left_to_cargo(self):
        self.assertEqual(lockfiles.stale("p/Cargo.lock", lock(("p", "0.1.0")), DEPENDENCIES), [])


class Search(unittest.TestCase):
    """The projects are found from the path-dependency graph of the tracked projects, not from a list or a name."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = self.dir.name
        subprocess.run(["git", "init", "-q", self.root], check=True)
        self.write("Cargo.toml", '[workspace]\nresolver = "2"\nmembers = ["crates/neoc", "crates/neoc-module"]\n')
        for name in ("neoc", "neoc-module"):
            self.package(f"crates/{name}", name, "0.3.0")
        self.members = lockfiles.workspace_members(self.root)

    def tearDown(self):
        self.dir.cleanup()

    def write(self, path, text, track=True):
        full = os.path.join(self.root, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8") as f:
            f.write(text)
        if track:
            subprocess.run(["git", "-C", self.root, "add", path], check=True)

    def package(self, folder, name, version, section="", standalone=False):
        self.write(f"{folder}/Cargo.toml",
                   f'[package]\nname = "{name}"\nversion = "{version}"\nedition = "2021"\n{section}'
                   + ("\n[workspace]\n" if standalone else ""))
        self.write(f"{folder}/src/lib.rs", "")

    def dependency(self, table, name):
        return f'\n[{table}]\n{name} = {{ path = "../../crates/{name}" }}\n'

    def test_a_project_is_found_by_its_path_dependency_of_any_kind(self):
        for table in ("dependencies", "dev-dependencies", "build-dependencies"):
            self.package("examples/a", "a", "0.1.0", self.dependency(table, "neoc-module"), standalone=True)
            self.write("examples/a/Cargo.lock", STALE)
            self.assertEqual(lockfiles.projects(self.root, self.members),
                             {"examples/a/Cargo.lock": {"neoc-module": "0.3.0"}}, table)

    def test_a_standalone_crate_that_shares_a_workspace_crates_name_is_not_a_workspace_dependency(self):
        self.package("examples/neoc", "neoc", "0.1.0", standalone=True)
        self.write("examples/neoc/Cargo.lock", lock(("neoc", "0.1.0")))
        self.assertEqual(lockfiles.projects(self.root, self.members), {})

    def test_a_project_whose_lockfile_does_not_record_its_new_path_dependency_is_still_found(self):
        self.package("examples/a", "a", "0.1.0", self.dependency("dependencies", "neoc-module"), standalone=True)
        self.write("examples/a/Cargo.lock", lock(("a", "0.1.0")))
        self.assertEqual(lockfiles.projects(self.root, self.members),
                         {"examples/a/Cargo.lock": {"neoc-module": "0.3.0"}})

    def test_a_path_dependency_on_a_crate_outside_the_workspace_is_not_one(self):
        self.package("examples/lib", "neoc-module", "0.1.0", standalone=True)  # same name, another manifest path
        self.package("examples/b", "b", "0.1.0",
                     '\n[dependencies]\nneoc-module = { path = "../lib" }\n', standalone=True)
        self.write("examples/b/Cargo.lock", lock(("b", "0.1.0"), ("neoc-module", "0.1.0")))
        self.assertEqual(lockfiles.projects(self.root, self.members), {})

    def test_untracked_and_the_workspaces_own_lockfiles_are_left_out(self):
        self.write("Cargo.lock", CURRENT)
        self.package("examples/a", "a", "0.1.0", self.dependency("dependencies", "neoc-module"), standalone=True)
        self.write("examples/a/Cargo.lock", STALE, track=False)
        self.assertEqual(lockfiles.projects(self.root, self.members), {})


SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "lockfiles.py")


class Cli(unittest.TestCase):
    """The script run as CI runs it, on a repository of real projects with real lockfiles (offline: path dependencies only)."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = self.dir.name
        subprocess.run(["git", "init", "-q", self.root], check=True)
        self.crate("crates/neoc-module", "neoc-module", "0.3.0")
        self.write("Cargo.toml", '[workspace]\nresolver = "2"\nmembers = ["crates/neoc-module"]\n')

    def tearDown(self):
        self.dir.cleanup()

    def write(self, path, text):
        full = os.path.join(self.root, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8") as f:
            f.write(text)

    def crate(self, folder, name, version, dependencies=""):
        """A crate of its own (a `[workspace]` of its own too, unless it is the workspace's member)."""
        own = "" if folder.startswith("crates/") else "\n[workspace]\n"
        self.write(f"{folder}/Cargo.toml", f'[package]\nname = "{name}"\nversion = "{version}"\nedition = "2021"\n'
                   f"\n[dependencies]\n{dependencies}{own}")
        self.write(f"{folder}/src/lib.rs", "")

    def lockfile(self, folder):
        subprocess.run(["cargo", "generate-lockfile", "--offline", "--manifest-path",
                        os.path.join(self.root, folder, "Cargo.toml")], check=True, capture_output=True)

    def check(self):
        subprocess.run(["git", "-C", self.root, "add", "-A"], check=True)
        return subprocess.run([sys.executable, SCRIPT, "check", "--root", self.root], capture_output=True, text=True)

    def test_a_stale_lockfile_reached_only_through_a_local_crate_fails(self):
        self.crate("examples/helper", "helper", "0.1.0", 'neoc-module = { path = "../../crates/neoc-module" }\n')
        self.crate("examples/app", "app", "0.1.0", 'helper = { path = "../helper" }\n')
        self.lockfile("examples/app")
        self.assertEqual(self.check().returncode, 0)
        path = os.path.join(self.root, "examples/app/Cargo.lock")
        with open(path, encoding="utf-8") as f:
            text = f.read()
        with open(path, "w", encoding="utf-8") as f:
            f.write(text.replace('version = "0.3.0"', 'version = "0.2.0"'))
        run = self.check()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("records neoc-module 0.2.0, but the workspace is at 0.3.0", run.stderr)

    def test_a_dependencys_dev_dependency_on_a_workspace_crate_is_not_locked_and_not_followed(self):
        # a standalone `neoc-module` 0.1.0 must not be judged against the workspace's 0.3.0 through a helper's tests
        self.write("examples/helper/Cargo.toml",
                   '[package]\nname = "helper"\nversion = "0.1.0"\nedition = "2021"\n\n[dev-dependencies]\n'
                   'neoc-module = { path = "../../crates/neoc-module" }\n\n[workspace]\n')
        self.write("examples/helper/src/lib.rs", "")
        self.crate("examples/app", "neoc-module", "0.1.0", 'helper = { path = "../helper" }\n')
        self.lockfile("examples/app")
        # a project that does lock the workspace crate, so the check has one to pass
        self.crate("examples/ok", "ok", "0.1.0", 'neoc-module = { path = "../../crates/neoc-module" }\n')
        self.lockfile("examples/ok")
        run = self.check()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("examples/ok/Cargo.lock: current", run.stdout)
        self.assertNotIn("examples/app", run.stdout + run.stderr)

    def test_an_unrelated_sibling_in_a_dependencys_workspace_does_not_fail_a_healthy_lockfile(self):
        self.write("examples/helper/Cargo.toml",
                   '[package]\nname = "helper"\nversion = "0.1.0"\nedition = "2021"\n\n[workspace]\nmembers = ["sibling"]\n')
        self.write("examples/helper/src/lib.rs", "")
        self.write("examples/helper/sibling/Cargo.toml",
                   '[package]\nname = "sibling"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n'
                   'neoc-module = { path = "../../../crates/neoc-module" }\n')
        self.write("examples/helper/sibling/src/lib.rs", "")
        # the project itself is a `neoc-module` at 0.1.0, which Cargo locks; the sibling's 0.3.0 is not in its resolution
        self.crate("examples/app", "neoc-module", "0.1.0", 'helper = { path = "../helper" }\n')
        self.lockfile("examples/app")
        self.crate("examples/ok", "ok", "0.1.0", 'neoc-module = { path = "../../crates/neoc-module" }\n')
        self.lockfile("examples/ok")
        run = self.check()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertNotIn("records neoc-module", run.stdout + run.stderr)

    def test_cargo_decides_a_lockfile_it_accepts_is_current(self):
        self.crate("examples/ok", "ok", "0.1.0", 'neoc-module = { path = "../../crates/neoc-module" }\n')
        self.lockfile("examples/ok")
        self.assertEqual(self.check().returncode, 0)

    def test_a_cycle_of_local_crates_ends(self):
        self.crate("examples/a", "a", "0.1.0", 'b = { path = "../b" }\n')
        self.crate("examples/b", "b", "0.1.0", 'a = { path = "../a" }\nneoc-module = { path = "../../crates/neoc-module" }\n')
        self.assertEqual(lockfiles.workspace_dependencies(self.root, "examples/a/Cargo.lock",
                                                          lockfiles.workspace_members(self.root)),
                         {"neoc-module": "0.3.0"})

    def test_a_valid_project_with_a_local_crate_of_a_workspace_crates_name_passes(self):
        self.crate("examples/other", "neoc-module", "0.1.0")
        self.crate("examples/app", "app", "0.1.0",
                   'ws = { path = "../../crates/neoc-module", package = "neoc-module" }\n'
                   'other = { path = "../other", package = "neoc-module" }\n')
        self.lockfile("examples/app")
        run = self.check()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("examples/app/Cargo.lock: current", run.stdout)


if __name__ == "__main__":
    unittest.main()
