#!/usr/bin/env python3
"""Find the lockfiles outside the workspace that record a workspace crate, and check they are current.

The examples, the module kit's example and the native test fixture are Cargo projects of their own, each with a
committed Cargo.lock that records the workspace crates it uses by path (`neoc-module`, `neoc-abi`, ...). A version bump
moves those crates, and `cargo build --locked` in a project whose lockfile still records the old version fails. Nothing
lists these projects by hand: every tracked Cargo.lock other than the workspace's own, beside a Cargo.toml with a path
dependency (normal, dev or build) on a workspace member, is one. Members are matched by manifest path, not by name.

    scripts/lockfiles.py list      the project folders, one per line, relative to the repository root
    scripts/lockfiles.py check     fail, naming the file, when one records another version than the workspace crate's,
                                   or when `cargo metadata --locked --offline` refuses it (fetched first)

    --root <dir>                   the repository to look in (default: the one this script is in)

Stdlib only, and Python 3.9+, the same exception as `scripts/affected.py` in AGENTS.md ( the manifests are read through `cargo metadata`, not parsed); `scripts/test_lockfiles.py` covers the rules. CI runs `check` in the lint job; the images workflow
refreshes the listed projects after it stamps a tag's version.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import re
import sys


def cargo_metadata(manifest: str, *flags: str) -> dict:
    """`cargo metadata --no-deps` of a manifest, parsed (no download, no lockfile needed)."""
    out = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--offline", "--format-version", "1", "--manifest-path", manifest, *flags],
        check=True, capture_output=True, text=True,
    ).stdout
    return json.loads(out)


def workspace_members(root: str) -> dict[str, tuple[str, str]]:
    """Each workspace member's real directory, with its name and version."""
    packages = cargo_metadata(os.path.join(root, "Cargo.toml"))["packages"]
    return {os.path.realpath(os.path.dirname(p["manifest_path"])): (p["name"], p["version"]) for p in packages}


def tracked_lockfiles(root: str) -> list[str]:
    """Every Cargo.lock that Git tracks, but the workspace's own, relative to the root (submodules are not searched)."""
    out = subprocess.run(["git", "-C", root, "ls-files", "-z", "--", "*Cargo.lock"],
                         check=True, capture_output=True, text=True).stdout
    return sorted(path for path in out.split("\0") if path and path != "Cargo.lock")


def path_packages(lock_text: str) -> dict[str, list[str]]:
    """The packages a lockfile records without a `source` (the project itself and its path dependencies): each name's
    versions, more than one when a workspace crate and an unrelated local crate share a name."""
    found: dict[str, list[str]] = {}
    for block in lock_text.split("[[package]]")[1:]:
        fields = dict(re.findall(r'^(name|version|source) = "([^"]*)"$', block, re.MULTILINE))
        if "source" not in fields and "name" in fields:
            found.setdefault(fields["name"], []).append(fields.get("version", ""))
    return found


def workspace_dependencies(root: str, lockfile: str, members: dict[str, tuple[str, str]]) -> dict[str, str]:
    """The workspace crates the project of a lockfile reaches by path (normal, dev or build), directly or through local
    crates outside the workspace, by manifest path and not by name, with each one's version in the workspace. A
    standalone crate that shares a workspace crate's name is not one, and a dependency added since the lockfile was
    written is one. Local manifests are followed once each, so a cycle ends."""
    found: dict[str, str] = {}
    visited: set[str] = set()
    start = os.path.join(root, os.path.dirname(lockfile), "Cargo.toml")
    pending = [start]
    while pending:
        manifest = pending.pop()
        folder = os.path.realpath(os.path.dirname(manifest))
        if folder in visited:
            continue
        visited.add(folder)
        for package in cargo_metadata(manifest)["packages"]:
            # every member belongs to the scan only in the project's own workspace; of a dependency's, the package
            # followed alone does (its siblings are not in the project's resolution)
            if manifest != start and os.path.realpath(package["manifest_path"]) != os.path.realpath(manifest):
                continue
            for dependency in package["dependencies"]:
                # Cargo locks dev-dependencies of the project's own members only, never of a dependency's
                if not dependency.get("path") or (dependency.get("kind") == "dev" and manifest != start):
                    continue
                target = os.path.realpath(dependency["path"])
                if target in members:
                    found[members[target][0]] = members[target][1]
                elif os.path.isfile(os.path.join(target, "Cargo.toml")):
                    pending.append(os.path.join(target, "Cargo.toml"))
    return found


def stale(lockfile: str, lock_text: str, dependencies: dict[str, str]) -> list[str]:
    """One message per workspace dependency the lockfile records at another version than the workspace's. A name the
    lockfile records more than once is ambiguous (a local crate of that name too): it is left to cargo, whose
    `--locked` resolution matches by manifest path."""
    recorded = path_packages(lock_text)
    return [
        f"{lockfile}: records {name} {recorded[name][0]}, but the workspace is at {version}; run "
        f"`cargo update --workspace --manifest-path {os.path.dirname(lockfile) or '.'}/Cargo.toml` and commit it"
        for name, version in sorted(dependencies.items())
        if len(recorded.get(name, [])) == 1 and recorded[name][0] != version
    ]


def projects(root: str, members: dict[str, tuple[str, str]]) -> dict[str, dict[str, str]]:
    """The lockfiles outside the workspace whose project depends on a workspace crate by path, each with those crates."""
    found = {}
    for lockfile in tracked_lockfiles(root):
        if not os.path.isfile(os.path.join(root, os.path.dirname(lockfile), "Cargo.toml")):
            continue
        dependencies = workspace_dependencies(root, lockfile, members)
        if dependencies:
            found[lockfile] = dependencies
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
    found = projects(root, workspace_members(root))
    if not found:
        print("no project outside the workspace depends on a workspace crate by path", file=sys.stderr)
        return 1
    failures = []
    for lockfile, dependencies in found.items():
        # cargo decides: a lockfile its locked resolution accepts is current, whatever the versions suggest; when it
        # refuses, a stale version says what to do, and cargo's own complaint is given when none can be named
        failure = cargo_refuses(root, lockfile)
        if failure:
            with open(os.path.join(root, lockfile), encoding="utf-8") as f:
                messages = stale(lockfile, f.read(), dependencies)
            failure = "\n".join(messages) if messages else failure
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
        for lockfile in projects(root, workspace_members(root)):
            print(os.path.dirname(lockfile))
        return 0
    return check(root)


if __name__ == "__main__":
    sys.exit(main())
