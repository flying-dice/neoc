#!/usr/bin/env python3
"""Select what a change can affect, so CI tests that and nothing else.

One selector, one source of truth: every workflow asks this script (through the `affected` composite action) what to
run. It lists the files changed between a base and a head, maps each to the workspace package whose directory holds it
(`cargo metadata`), expands to everything that depends on a changed package, transitively (normal, dev and build
dependencies), and reports which products are affected. See the "CI: only what a change can affect" section of
AGENTS.md for the rules and how a new suite plugs in.

    scripts/affected.py --base <sha> --head <sha>            changed files from `git diff base head`
    scripts/affected.py --base <sha> --head <sha> --merge-base   ... from the merge base (a pull request)
    scripts/affected.py --full-reason "nightly"              run everything
    scripts/affected.py --files-from list.txt                 take the changed files from a list instead of git
    scripts/affected.py --github-output "$GITHUB_OUTPUT"      also append the outputs for a workflow

Stdlib only. The rules are the tables below; `scripts/test_affected.py` covers them and
`scripts/features/affected.feature` (behave) specifies the entry point on temporary Git repositories.
"""

from __future__ import annotations

import argparse
import fnmatch
import json
import os
import posixpath
import re
import subprocess
import sys

# Paths that cannot change what runs: prose and agent configuration. A change made only of these runs the doc checks.
# Markdown is NOT listed by extension: whether a file is documentation depends on where it is and whether the build
# reads it (see `is_docs`). The vaults' stories and index are read by the spec and the bench (see STORY_VAULT).
DOCS = [
    "requirements/*",
    "*/requirements/*",
    "_docs/*",
    ".claude/*",
    ".agents/*",
    ".issues/*",
    ".gitmodules",
    ".gitignore",
    "CODEOWNERS",
    "LICENSE*",
]
# Documentation that lives inside a package directory is only the prose a reader opens: its docs/ and requirements/
# folders and the Markdown at its root (README.md, CHANGELOG.md). Everything else under a package directory (templates,
# console assets, fixtures, any .md among them) is an input of that package, and so is any file its sources embed with
# include_str!/include_bytes!. This is derived from the layout and the sources, so a new template needs no list entry.
PACKAGE_PROSE_DIRS = ("docs/", "requirements/")
EMBED = re.compile(r"""include_(?:str|bytes)!\(\s*"([^"]+)"\s*\)""")
# The story vaults are read by the spec's traceability harness (collection fails when a story or criterion changes
# under a test) and by `bench.py validate`: crates/<product>/requirements/{index.md,stories/*}.
STORY_VAULT = re.compile(r"^crates/([^/]+)/requirements/(?:index\.md|stories/.+)$")
# Except where the content is test input: an example project's README is read by the spec (spec/neoc/test_examples.py).
NOT_DOCS = ["examples/*"]

# The log of Lute's bugs: feature files cite its files, and the features suite fails a citation of a file that is gone.
LUTE_ISSUES = ".issues/lute/"

# A shared root: it changes how every crate builds, is linted or is checked, so everything runs.
FULL = [
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "clippy.toml",
    "rustfmt.toml",
    "deny.toml",
    ".cargo/*",
    ".github/workflows/*",
    ".github/actions/*",
    "scripts/affected.py",
    "scripts/test_affected.py",
    "scripts/features/*",
    "scripts/check-toolchain-pin.sh",
    "scripts/stamp-version.sh",
]

# Paths that touch an image or a benchmark and no Rust package, even when they sit inside a package's directory.
IMAGE_FILES = ["Dockerfile", ".dockerignore", "crates/neocloud/Dockerfile", "crates/neocloud/compose.yaml", "crates/neocloud/nginx.conf"]
BENCH = ["crates/neocloud/benchmarks/*", "crates/neoc/benchmarks/*"]
# Installers are shipped, not built or tested here; the coverage tool is run by hand, and its rules are checked by the
# lint job (scripts/lute-coverage.check.sh, scripts/lute.check.sh), which runs on every change, as does the lockfile check.
INERT = [
    "scripts/install.sh",
    "scripts/install.ps1",
    "scripts/check-neoc.sh",
    "scripts/check-slow.sh",
    "scripts/lute-coverage.sh",
    "scripts/lute-coverage.check.sh",
    "scripts/lute.check.sh",
    # the out-of-workspace lockfile check (lint, every change) and its unit tests; the images workflow lists with it on a
    # tag, which runs everything anyway
    "scripts/lockfiles.py",
    "scripts/test_lockfiles.py",
    # its black-box spec (behave, in the lint job) and the step definitions: they drive that script alone
    "scripts/features/lockfiles.feature",
    "scripts/features/steps/lockfiles_steps.py",
    "STATUS.md",
]

KIT = "tooling/module-kit/"
CONSOLE = "crates/neocloud/console/"
# What the module kit is built from: a change to either makes the kit's own suite and image relevant.
KIT_PACKAGES = {"neoc-module", "neoc-module-spec"}
# Examples are native-module and Luau projects the spec and `neoc`'s module tests build and run.
EXAMPLES = "examples/"
# The Lute scoreboard (story 030): its script, its self-check, its fixtures, its floor and the pinned Lute that runs
# them (scripts/lute.sh, scripts/lute.ps1). It runs the `neoc` binary over Lute's own tests, so it runs whenever `neoc`
# is affected (the Lute crates, `neoc-vm-core` and everything else `neoc` is built from, Lute's checkout included) and
# when any of its own files change, which select `neoc` so that the job that runs it builds the binary.
LUTE_SCOREBOARD = ("scripts/lute-tests", "scripts/lute.sh", "scripts/lute.ps1")
# Inputs both executable specs consume that Cargo's graph does not connect to the `neoc` package: the native fixture
# crate is excluded from the workspace and built by the harness (spec/harness/native.py) for the neoc spec and for the
# NeoCloud spec's native node. This one is an explicit, documented map: the harness builds it by a path in code, which
# is not reliably derivable. A new such input is one line here (and a scenario in scripts/features).
SPEC_FIXTURES = {"crates/neoc-module/tests/fixture/": ("spec_neoc", "spec_neocloud")}


def matches(path: str, patterns: list[str]) -> bool:
    return any(fnmatch.fnmatchcase(path, p) for p in patterns)


class Workspace:
    """The workspace's packages and who depends on whom, from `cargo metadata --no-deps`."""

    def __init__(self, metadata: dict, root: str | None = None):
        root = (root or metadata["workspace_root"]).rstrip("/") + "/"
        members = {p["name"]: p for p in metadata["packages"]}
        self.names = sorted(members)
        self.dirs: dict[str, str] = {}
        for name, p in members.items():
            manifest = p["manifest_path"]
            assert manifest.startswith(root), f"{manifest} is outside {root}"
            self.dirs[name] = manifest[len(root):].rsplit("Cargo.toml", 1)[0]  # "crates/neoc/" ("" for the root)
        # reverse[dep] = packages that depend on dep, by any kind of dependency (normal, dev, build)
        self.reverse: dict[str, set[str]] = {n: set() for n in members}
        for name, p in members.items():
            for dep in p["dependencies"]:
                if dep["name"] in members and dep["name"] != name:
                    self.reverse[dep["name"]].add(name)

    def owner(self, path: str) -> str | None:
        """The package whose directory holds the file: the deepest one (neocloud-domain, not neocloud)."""
        best, best_len = None, -1
        for name, d in self.dirs.items():
            if d and path.startswith(d) and len(d) > best_len:
                best, best_len = name, len(d)
        return best

    def embedded(self, path: str, root: str = ".") -> bool:
        """Does a Rust source of the file's package embed it (include_str!/include_bytes! with a literal path)?"""
        owner = self.owner(path)
        if owner is None:
            return False
        for here, _, names in os.walk(os.path.join(root, self.dirs[owner])):
            for name in names:
                if not name.endswith(".rs"):
                    continue
                source = os.path.join(here, name)
                try:
                    text = open(source, encoding="utf-8").read()
                except OSError:
                    continue
                rel = posixpath.dirname(os.path.relpath(source, root).replace(os.sep, "/"))
                if any(posixpath.normpath(posixpath.join(rel, lit)) == path for lit in EMBED.findall(text)):
                    return True
        return False

    def is_docs(self, path: str, root: str = ".") -> bool:
        """Prose only: no build, test or spec reads it."""
        if matches(path, NOT_DOCS):
            return False
        if matches(path, DOCS):
            return True
        if not path.endswith(".md"):
            return False
        owner = self.owner(path)
        if owner is None:
            return True  # Markdown outside every package (the repository's own README, AGENTS.md ...)
        inside = path[len(self.dirs[owner]):]
        if inside.startswith(PACKAGE_PROSE_DIRS) or "/" not in inside:
            return not self.embedded(path, root)  # a package's root README is prose unless a source embeds it
        return False  # templates/, console/, fixtures/ ...: an input of the package

    def dependents(self, changed: set[str]) -> set[str]:
        seen, todo = set(changed), list(changed)
        while todo:
            for dependent in self.reverse[todo.pop()]:
                if dependent not in seen:
                    seen.add(dependent)
                    todo.append(dependent)
        return seen


def select(ws: Workspace, files: list[str], full_reason: str | None = None) -> dict:
    """The selection for a list of changed files (or everything, when full_reason is given)."""
    changed: set[str] = set()
    flags = {
        k: False
        for k in ("console", "kit_path", "images_path", "bench_path", "spec_neoc", "spec_neocloud", "deps", "lute_path")
    }
    docs = other = 0
    reasons: list[str] = []

    def force(reason: str) -> None:
        nonlocal full_reason
        full_reason = full_reason or reason

    for path in sorted(set(files)):
        base = path.rsplit("/", 1)[-1]
        if base in ("Cargo.toml", "Cargo.lock", "deny.toml"):
            flags["deps"] = True
        story = STORY_VAULT.match(path)
        if story:
            # read by the spec's traceability and by the bench inventory: not prose, even though it is Markdown
            other += 1
            flags["spec_neocloud" if story.group(1) == "neocloud" else "spec_neoc"] = True
            flags["bench_path"] = True
            continue
        if path.startswith(LUTE_ISSUES):
            # a `@lute-bug` scenario must cite a file here, and the features suite (a test target of `neoc`) checks that it
            # is there, so a change to the log is not prose: it runs neoc's features
            other += 1
            changed.add("neoc")
            continue
        if ws.is_docs(path):
            docs += 1
            continue
        if matches(path, INERT):
            docs += 1  # shipped or advisory files: they run nothing, so a change of only these is "documentation only" too
            continue
        other += 1
        if matches(path, FULL):
            force(f"{path} is a shared root")
        elif matches(path, IMAGE_FILES):
            flags["images_path"] = True
            flags["spec_neoc"] |= not path.startswith("crates/neocloud/")
            flags["spec_neocloud"] = True
        elif matches(path, BENCH):
            flags["bench_path"] = True
        elif path.startswith("spec/"):
            neoc, cloud = path.startswith("spec/neoc/"), path.startswith("spec/neocloud/")
            flags["spec_neoc"] |= neoc or not cloud  # the harness and its configuration serve both suites
            flags["spec_neocloud"] |= cloud or not neoc
        elif fixture := next((v for k, v in SPEC_FIXTURES.items() if path.startswith(k)), None):
            for flag in fixture:
                flags[flag] = True
            if (owner := ws.owner(path)) is not None:
                changed.add(owner)
        elif path.startswith(KIT):
            flags["kit_path"] = True
        elif path.startswith(LUTE_SCOREBOARD):
            changed.add("neoc")
            flags["lute_path"] = True
        elif path.startswith(EXAMPLES):
            changed.add("neoc")  # neoc's module tests build the Rust examples
            flags["spec_neoc"] = True
            flags["spec_neocloud"] = True  # both specs bundle, build or deploy them (incl. hash-tool via `example_libs`)
        elif (owner := ws.owner(path)) is not None:
            changed.add(owner)
            flags["console"] |= path.startswith(CONSOLE)
        else:
            force(f"{path} is not mapped to a package, a product or a documentation path")

    full = full_reason is not None
    affected = set(ws.names) if full else ws.dependents(changed)
    neoc, neocloud = "neoc" in affected, "neocloud" in affected
    kit = full or flags["kit_path"] or bool(affected & KIT_PACKAGES)
    images = full or flags["images_path"] or kit or neoc or neocloud
    packages = sorted(affected)
    cloud = [p for p in ws.names if p.startswith("neocloud")]  # built for Linux and macOS only: Windows leaves them out
    cargo = "--workspace" if full else " ".join(f"-p {p}" for p in packages)  # empty means "nothing to run": never run cargo bare
    cargo_no_cloud = (
        ("--workspace " + " ".join(f"--exclude {p}" for p in cloud)).strip()
        if full
        else " ".join(f"-p {p}" for p in packages if p not in cloud)
    )
    return {
        "full": full,
        "reason": full_reason or ("no change" if not files else "documentation only" if not other else "selected by dependency and path"),
        "docs_only": bool(files) and not other and not full,
        "rust": bool(packages),
        "packages": packages,
        "packages_no_neocloud": [p for p in packages if p not in cloud],
        "cargo_args": cargo,
        "cargo_args_no_neocloud": cargo_no_cloud,
        "neoc": neoc,
        "neocloud": neocloud,
        "console": full or flags["console"],
        "kit": kit,
        "images": images,
        "spec_neoc": full or flags["spec_neoc"] or neoc,
        "spec_neocloud": full or flags["spec_neocloud"] or neocloud,
        "bench": full or flags["bench_path"] or neoc or neocloud,
        "deps": full or flags["deps"],
        "lute": full or flags["lute_path"] or neoc,
        "changed_files": len(set(files)),
    }


def cargo_metadata() -> dict:
    return json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--no-deps", "--offline"]))


def git_files(base: str, head: str, merge_base: bool) -> list[str] | None:
    """The changed files, or None when the base cannot be resolved (new branch, force push, first push)."""
    zero = set("0")
    if not base or set(base) <= zero:
        return None
    for ref in (base, head):
        if subprocess.run(["git", "cat-file", "-e", f"{ref}^{{commit}}"], capture_output=True).returncode:
            return None
    spec = [f"{base}...{head}"] if merge_base else [base, head]
    out = subprocess.run(["git", "diff", "--name-only", "--no-renames", *spec], capture_output=True, text=True)
    return out.stdout.splitlines() if out.returncode == 0 else None


def as_github(result: dict) -> list[str]:
    lines = []
    for key, value in result.items():
        if isinstance(value, bool):
            value = "true" if value else "false"
        elif isinstance(value, list):
            lines.append(f"{key}_json={json.dumps(value)}")
            value = " ".join(value)
        lines.append(f"{key}={value}")
    return lines


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--base", default="")
    ap.add_argument("--head", default="HEAD")
    ap.add_argument("--merge-base", action="store_true", help="diff from the merge base of base and head (pull requests)")
    ap.add_argument("--full-reason", help="run everything, for this reason (a tag, the nightly run, a manual full run)")
    ap.add_argument("--files-from", help="a file with one changed path per line, in place of git")
    ap.add_argument("--metadata", help="a saved `cargo metadata --no-deps` JSON, in place of running cargo")
    ap.add_argument("--github-output", help="append key=value outputs to this file ($GITHUB_OUTPUT)")
    args = ap.parse_args(argv)

    if args.metadata:
        with open(args.metadata) as f:
            metadata = json.load(f)
    else:
        metadata = cargo_metadata()
    ws = Workspace(metadata)

    reason = args.full_reason
    files: list[str] = []
    if not reason:
        if args.files_from:
            with open(args.files_from) as f:
                files = [line.strip() for line in f if line.strip()]
        else:
            listed = git_files(args.base, args.head, args.merge_base)
            if listed is None:
                reason = f"the diff base {args.base or '(none)'!r} is unknown"
            else:
                files = listed
    result = select(ws, files, reason)

    print(json.dumps(result, indent=2))
    if args.github_output:
        with open(args.github_output, "a") as f:
            f.write("\n".join(as_github(result)) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
