#!/usr/bin/env python3
"""Find the lockfiles outside the workspace that record a workspace crate, and check they are current.

The examples, the module kit's example and the native test fixture are Cargo projects of their own, each with a
committed Cargo.lock that records the workspace crates it uses by path (`neoc-module`, `neoc-abi`, ...). A version bump
moves those crates, and `cargo build --locked` in a project whose lockfile still records the old version fails. Nothing
lists these projects by hand: every tracked Cargo.lock other than the workspace's own that records a workspace crate
as a path package is one.

    scripts/lockfiles.py list      the project folders, one per line, relative to the repository root
    scripts/lockfiles.py check     fail, naming the file, when one records another version than the workspace crate's,
                                   or when `cargo metadata --locked --offline` refuses it (fetched first)

    --root <dir>                   the repository to look in (default: the one this script is in)

Stdlib only; `scripts/test_lockfiles.py` covers the rules. CI runs `check` in the lint job; the images workflow
refreshes the listed projects after it stamps a tag's version.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tomllib


def workspace_versions(root: str) -> dict[str, str]:
    """Each workspace member's name and version, from `cargo metadata --no-deps` (no download needed)."""
    out = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--offline", "--format-version", "1",
         "--manifest-path", os.path.join(root, "Cargo.toml")],
        check=True, capture_output=True, text=True,
    ).stdout
    return {p["name"]: p["version"] for p in json.loads(out)["packages"]}


def tracked_lockfiles(root: str) -> list[str]:
    """Every Cargo.lock that Git tracks, but the workspace's own, relative to the root (submodules are not searched)."""
    out = subprocess.run(["git", "-C", root, "ls-files", "-z", "--", "*Cargo.lock"],
                         check=True, capture_output=True, text=True).stdout
    return sorted(path for path in out.split("\0") if path and path != "Cargo.lock")


def path_packages(lock_text: str) -> dict[str, str]:
    """The packages a lockfile records without a `source`: the project itself and its path dependencies."""
    return {p["name"]: p["version"] for p in tomllib.loads(lock_text).get("package", []) if "source" not in p}


def recorded(lock_text: str, workspace: dict[str, str]) -> dict[str, str]:
    """The workspace crates a lockfile records by path, with the version it records for each."""
    return {name: version for name, version in path_packages(lock_text).items() if name in workspace}


def stale(lockfile: str, lock_text: str, workspace: dict[str, str]) -> list[str]:
    """One message per workspace crate the lockfile records at another version than the workspace's."""
    return [
        f"{lockfile}: records {name} {version}, but the workspace is at {workspace[name]}; run "
        f"`cargo update --workspace --manifest-path {os.path.dirname(lockfile) or '.'}/Cargo.toml` and commit it"
        for name, version in sorted(recorded(lock_text, workspace).items())
        if version != workspace[name]
    ]


def projects(root: str, workspace: dict[str, str]) -> list[str]:
    """The lockfiles outside the workspace that record a workspace crate."""
    found = []
    for lockfile in tracked_lockfiles(root):
        with open(os.path.join(root, lockfile), encoding="utf-8") as f:
            if recorded(f.read(), workspace):
                found.append(lockfile)
    return found


def cargo_refuses(root: str, lockfile: str) -> str | None:
    """Fetch the project's locked dependencies, then resolve it with `cargo metadata --locked --offline`: cargo's
    complaint when either refuses the lockfile as committed, None when it resolves unchanged."""
    manifest = os.path.join(root, os.path.dirname(lockfile), "Cargo.toml")
    for command in (["cargo", "fetch", "--locked"],
                    ["cargo", "metadata", "--locked", "--offline", "--format-version", "1"]):
        run = subprocess.run([*command, "--manifest-path", manifest], cwd=root, capture_output=True, text=True)
        if run.returncode != 0:
            return f"{lockfile}: `{' '.join(command)}` failed:\n{run.stderr.strip()}"
    return None


def check(root: str) -> int:
    workspace = workspace_versions(root)
    found = projects(root, workspace)
    if not found:
        print("no lockfile outside the workspace records a workspace crate", file=sys.stderr)
        return 1
    failures = []
    for lockfile in found:
        with open(os.path.join(root, lockfile), encoding="utf-8") as f:
            messages = stale(lockfile, f.read(), workspace)
        # a stale version says what to do; cargo, which would refuse it too, is only asked about the rest
        failure = "\n".join(messages) if messages else cargo_refuses(root, lockfile)
        if failure:
            failures.append(failure)
        else:
            print(f"{lockfile}: current")
    for failure in failures:
        print(failure, file=sys.stderr)
    return 1 if failures else 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["list", "check"])
    parser.add_argument("--root", default=os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    args = parser.parse_args(argv)
    root = os.path.abspath(args.root)
    if args.command == "list":
        for lockfile in projects(root, workspace_versions(root)):
            print(os.path.dirname(lockfile))
        return 0
    return check(root)


if __name__ == "__main__":
    sys.exit(main())
