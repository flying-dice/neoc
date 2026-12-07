"""Unit tests for scripts/lockfiles.py: python3 -m unittest discover -s scripts"""

import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import lockfiles  # noqa: E402

WORKSPACE = {"neoc-module": "0.3.0", "neoc-abi": "0.3.0", "neoc": "0.3.0"}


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
# a crate from a registry that shares a workspace crate's name is not the workspace crate
NO_PATH = lock(("tool", "0.1.0"), ("neoc", "0.0.1", REGISTRY), ("mlua", "0.11.4", REGISTRY))


class Rules(unittest.TestCase):
    def test_a_path_package_is_one_without_a_source(self):
        self.assertEqual(lockfiles.path_packages(CURRENT),
                         {"fast_hash": "0.1.0", "neoc-abi": "0.3.0", "neoc-module": "0.3.0"})

    def test_recorded_keeps_the_workspace_crates_only(self):
        self.assertEqual(lockfiles.recorded(CURRENT, WORKSPACE), {"neoc-abi": "0.3.0", "neoc-module": "0.3.0"})
        self.assertEqual(lockfiles.recorded(NO_PATH, WORKSPACE), {})

    def test_a_current_lockfile_is_not_stale(self):
        self.assertEqual(lockfiles.stale("examples/fast_hash/Cargo.lock", CURRENT, WORKSPACE), [])

    def test_a_stale_lockfile_is_named_with_the_versions_and_the_fix(self):
        [message] = lockfiles.stale("examples/fast_hash/Cargo.lock", STALE, WORKSPACE)
        self.assertTrue(message.startswith("examples/fast_hash/Cargo.lock: records neoc-module 0.2.0"), message)
        self.assertIn("the workspace is at 0.3.0", message)
        self.assertIn("cargo update --workspace --manifest-path examples/fast_hash/Cargo.toml", message)


class Search(unittest.TestCase):
    """The projects are found by searching the tracked files, not from a list."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = self.dir.name
        subprocess.run(["git", "init", "-q", self.root], check=True)

    def tearDown(self):
        self.dir.cleanup()

    def write(self, path, text, track=True):
        full = os.path.join(self.root, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8") as f:
            f.write(text)
        if track:
            subprocess.run(["git", "-C", self.root, "add", path], check=True)

    def test_every_tracked_lockfile_that_records_a_workspace_crate_and_nothing_else(self):
        self.write("Cargo.lock", CURRENT)  # the workspace's own
        self.write("examples/fast_hash/Cargo.lock", STALE)
        self.write("tooling/kit/example/Cargo.lock", CURRENT)
        self.write("examples/plain/Cargo.lock", NO_PATH)  # records no workspace crate
        self.write("examples/scratch/Cargo.lock", STALE, track=False)  # not tracked: a build's leftover
        self.write("target/debug/Cargo.lock", STALE, track=False)
        self.assertEqual(lockfiles.projects(self.root, WORKSPACE),
                         ["examples/fast_hash/Cargo.lock", "tooling/kit/example/Cargo.lock"])


if __name__ == "__main__":
    unittest.main()
