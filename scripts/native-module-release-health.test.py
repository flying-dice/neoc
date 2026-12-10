#!/usr/bin/env python3
"""Acceptance checks for the health contract of native-module-release.yml (story 029, criteria 15 to 17).

The release workflow's own `run:` blocks are cut out and run, unchanged, under bash against a temporary `dist/` of real
archives, a fake `gh` (the contents API serving the metrics branch's history.json, and `release view|upload|create`
recording what would be attached) and a fake `cargo` for the pins job. Nothing leaves the machine. Standard library only.

    python3 -I scripts/native-module-release-health.test.py

Needs bash and git; run it where the CI runs it (Linux) for the faithful result.
"""
import importlib.util
import io
import json
import os
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import unittest
import hashlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = Path(os.environ.get("NATIVE_MODULE_RELEASE") or ROOT / ".github" / "workflows" / "native-module-release.yml")
BASH = shutil.which("bash") or "bash"
WINDOWS = sys.platform == "win32"
REPO, SHA, TAG, NAME, VERSION, NEOC = "owner/module", "a" * 40, "v0.3.3", "demo", "0.3.3", "0.3.3"
TARGETS = ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-apple-darwin"]
CHECK = "Check the packages and write neoc-health-v1.json"
ATTACH = "Attach the archives, checksums and neoc-health-v1.json"

_spec = importlib.util.spec_from_file_location("metrics_test", ROOT / "scripts" / "native-module-metrics.test.py")
helpers = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(helpers)  # steps_of and job_lines: the same step cutter as the publisher's checks


def posix(path):
    return Path(path).as_posix()


def workflow_text():
    return WORKFLOW.read_text(encoding="utf-8")


def step(name, job):
    found = [s for s in helpers.steps_of(helpers.job_lines(workflow_text(), job)) if s["name"] == name]
    assert len(found) == 1, name
    return found[0]


def record(run_number=7, attempt=1, commit=SHA, run_id=None, **extra):
    r = {"run_id": run_id or 9000 + run_number, "run_number": run_number, "attempt": attempt, "commit": commit, "status": "success",
         "date": "2026-12-09T10:24:18Z", "runtime": "0.3.2",
         "jobs": {"one NeoC version": "success", "kit (linux/amd64)": "success"},
         "platforms": {"amd64": {"coverage": {"units": {"total": 79, "covered": 79}, "features": {"total": 79, "covered": 79}},
                                 "timings": {"decode_small": 21.891}, "fingerprint": "c" * 64},
                       "arm64": {"coverage": {}, "timings": {}}}}
    r.update(extra)
    return r


FAKE_GH = r'''#!/usr/bin/env bash
# The contents API for the metrics branch, the release API and `gh release`. Anything else fails, as a missing permission would.
printf '%s\n' "$*" >> "$FIXTURES/gh.log"
case "$1" in
  api)
    shift
    [ "$1" = -H ] && { printf 'header %s\n' "$2" >> "$FIXTURES/gh.log"; shift 2; }
    case "$1" in
      "repos/owner/module/contents/history.json?ref=metrics")
        [ ! -f "$FIXTURES/forbidden" ] || { echo "fake gh: HTTP 403 Resource not accessible by integration" >&2; exit 1; }
        [ -f "$FIXTURES/history.json" ] || { echo "fake gh: HTTP 404 Not Found" >&2; exit 1; }
        cat "$FIXTURES/history.json" ;;
      "repos/owner/module/releases?per_page=100")
        [ "$2" = "--paginate" ] && [ "$3" = "--jq" ] && [ "$4" = ".[] | select(.draft) | .tag_name" ] || exit 64
        if [ -f "$FIXTURES/draft-tag" ]; then cat "$FIXTURES/draft-tag"; fi ;;
      "repos/owner/module/releases/tags/$GITHUB_REF_NAME")
        [ ! -f "$FIXTURES/release-error" ] || { echo "fake gh: HTTP 502 Bad Gateway" >&2; exit 1; }
        [ -f "$FIXTURES/release.json" ] || { echo "fake gh: HTTP 404 Not Found" >&2; exit 1; }
        cat "$FIXTURES/release.json" ;;
      *) echo "fake gh: unexpected $1" >&2; exit 1 ;;
    esac ;;
  release)
    case "$2" in
      upload|create) { echo "$2"; shift 2; printf '%s\n' "$@"; } > "$FIXTURES/release.args" ;;
      download)  # gh release download TAG --pattern NAME --dir DIR --repo R
        while [ $# -gt 0 ]; do case "$1" in --pattern) name="$2" ;; --dir) dir="$2" ;; esac; shift; done
        cp "$FIXTURES/published/$name" "$dir/$name" ;;
      *) exit 64 ;;
    esac ;;
  *) exit 64 ;;
esac
'''

FAKE_CARGO = r'''#!/usr/bin/env bash
# `cargo metadata --manifest-path <p>`: one package at 0.3.3 whose manifest is <p>
while [ $# -gt 0 ]; do [ "$1" = --manifest-path ] && manifest="$2"; shift; done
printf '{"packages":[{"name":"demo","version":"0.3.3","manifest_path":"%s"}]}\n' "$manifest"
'''


def archive_name(target, name=NAME, version=VERSION):
    return f"neoc-{name}-{version}-{target}.tar.gz"


def make_archive(dist, target, manifest=None, members=None, raw=None, version=VERSION):
    """A package as the release workflow builds it: library, declarations and manifest.json in a gzipped tar."""
    ext = "dylib" if target.endswith("apple-darwin") else "so"
    library = f"neoc-{NAME}.{ext}"
    manifest_data = dict(name=NAME, version=version, target=target, abi="neoc-module/1 luau/740 mlua/0.12.2", neoc=NEOC,
                         library=library, types=f"types/{NAME}.d.luau")
    manifest_data.update(manifest or {})
    files = {library: b"\x7fELF", f"types/{NAME}.d.luau": b"declare", "manifest.json": json.dumps(manifest_data).encode()}
    files.update(members or {})
    path = Path(dist) / archive_name(target, version=version)
    if raw is not None:
        path.write_bytes(raw)
    else:
        with tarfile.open(path, "w:gz") as tar:
            for member, content in files.items():
                if content is None:
                    continue
                info = tarfile.TarInfo(member)
                info.size = len(content)
                tar.addfile(info, io.BytesIO(content))
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    (Path(dist) / (path.name + ".sha256")).write_text(f"{digest}  {path.name}\n")


class World:
    def __init__(self, case, targets=TARGETS, version=VERSION):
        self.tmp = Path(tempfile.mkdtemp(prefix="release-health-"))
        case.addCleanup(shutil.rmtree, self.tmp, True)
        self.workspace, self.bin, self.temp, self.fixtures = (self.tmp / n for n in ("workspace", "bin", "runner-temp", "fixtures"))
        for d in (self.workspace / "dist", self.bin, self.temp, self.fixtures):
            d.mkdir(parents=True)
        self.dist, self.targets, self.version = self.workspace / "dist", list(targets), version
        for t in targets:
            make_archive(self.dist, t, version=version)
        for name, text in (("gh", FAKE_GH), ("cargo", FAKE_CARGO)):
            (self.bin / name).write_text(text, newline="\n")
            (self.bin / name).chmod(0o755)

    def env(self, **extra):
        env = {k: v for k, v in os.environ.items() if k in ("SYSTEMROOT", "TEMP", "TMP", "LANG")}
        env.update(PATH=f"{posix(self.bin)}:{os.environ['PATH']}", HOME=posix(self.tmp), GITHUB_REPOSITORY=REPO, GITHUB_SHA=SHA,
                   GITHUB_REF_NAME=f"v{self.version}", GITHUB_REF_TYPE="tag", GITHUB_RUN_ID="5551234", GITHUB_RUN_ATTEMPT="2", NAME=NAME,
                   VERSION=self.version, NEOC=NEOC, SPEC="true", TARGETS=",".join(self.targets), RUNNER_TEMP=posix(self.temp),
                   FIXTURES=posix(self.fixtures), GH_TOKEN="secret-token")
        env.update(extra)
        return env

    def run(self, name, job="publish", cwd=None, **extra):
        return subprocess.run([BASH, "-e", "-o", "pipefail", "-c", step(name, job)["run"]], cwd=cwd or self.workspace,
                              env=self.env(**extra), capture_output=True, text=True, timeout=120)

    def check(self, **extra):
        return self.run(CHECK, **extra)

    def history(self, records):
        (self.fixtures / "history.json").write_text(records if isinstance(records, str) else json.dumps(records))

    def health_path(self):
        return self.temp / "health" / "neoc-health-v1.json"

    def health(self):
        return json.loads(self.health_path().read_text())

    def written(self):
        return self.health_path().exists()


@unittest.skipIf(WINDOWS, "runs the workflow's steps under bash on Linux")
class Contract(unittest.TestCase):
    def test_the_contract_has_the_agreed_envelope(self):
        w = World(self)
        w.history([record(7), record(8, commit="b" * 40)])
        done = w.check()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        health = w.health()
        self.assertEqual(list(health), ["schema", "repository", "version", "commit", "release_run_id", "release_run_attempt", "neoc", "abi", "spec", "packages", "ci"])
        self.assertEqual((health["schema"], health["repository"], health["version"], health["commit"]), (1, REPO, TAG, SHA))
        self.assertEqual((health["release_run_id"], health["release_run_attempt"]), (5551234, 2))
        self.assertEqual((health["neoc"], health["abi"], health["spec"]), (NEOC, "neoc-module/1 luau/740 mlua/0.12.2", True))
        self.assertEqual(health["packages"], [{"target": t, "archive": archive_name(t), "checksum": archive_name(t) + ".sha256"} for t in TARGETS])
        self.assertEqual(list(health["ci"]), ["run_id", "run_number", "attempt", "commit", "status", "date", "runtime", "jobs", "platforms"])
        self.assertEqual(health["ci"], {k: record(7)[k] for k in health["ci"]})
        self.assertEqual(health["ci"]["platforms"]["arm64"], {"coverage": {}, "timings": {}})
        # the contents API is asked for the raw metrics history, with this repository's token, no checkout
        log = (w.fixtures / "gh.log").read_text()
        self.assertIn("repos/owner/module/contents/history.json?ref=metrics", log)
        self.assertIn("header Accept: application/vnd.github.raw+json", log)

    def test_the_newest_run_of_this_exact_commit_wins_by_run_number_then_attempt(self):
        w = World(self)
        w.history([record(5, 1), record(7, 1), record(7, 2), record(6, 9), record(9, 1, commit="b" * 40), record(9, 1, commit=SHA[:12]),
                   record(9, 1, commit=SHA.upper()), record(10, 1, commit="b" * 40)])
        self.assertEqual(w.check().returncode, 0)
        self.assertEqual((w.health()["ci"]["run_number"], w.health()["ci"]["attempt"]), (7, 2))

    def test_ci_that_is_missing_or_unusable_is_null_and_never_stops_the_contract(self):
        cases = {
            "no history on the branch": lambda w: None,
            "no read right": lambda w: (w.fixtures / "forbidden").write_text(""),
            "not json": lambda w: w.history("nope"),
            "NaN": lambda w: w.history('[{"run_number": NaN}]'),
            "not a list": lambda w: w.history("{}"),
            "empty": lambda w: w.history([]),
            "no run of this commit yet": lambda w: w.history([record(7, commit="b" * 40)]),
            "too large": lambda w: w.history('["' + "x" * (8 * (1 << 20)) + '"]'),
            "a status that is neither": lambda w: w.history([record(7, status="great")]),
            "a commit in capitals": lambda w: w.history([record(7, commit=SHA.upper())]),
            "a run number of text": lambda w: w.history([dict(record(7), run_number="7")]),
            "a negative attempt": lambda w: w.history([record(7, attempt=-1)]),
            "a platform that is not an architecture": lambda w: w.history([record(7, platforms={"riscv": {}})]),
            "coverage above its total": lambda w: w.history([record(7, platforms={"amd64": {"coverage": {"units": {"total": 1, "covered": 2}}}})]),
            "a timing of NaN-like text": lambda w: w.history([record(7, platforms={"amd64": {"timings": {"a": "fast"}}})]),
            "a runtime that is not a version": lambda w: w.history([record(7, runtime="0.3.0; rm -rf ~")]),
            "a job result that is not one": lambda w: w.history([record(7, jobs={"kit": "<script>"})]),
        }
        for label, arrange in cases.items():
            with self.subTest(label):
                w = World(self)
                arrange(w)
                done = w.check()
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
                self.assertIsNone(w.health()["ci"])
                self.assertEqual(len(w.health()["packages"]), 4)

    def test_the_newest_match_being_invalid_is_not_replaced_by_an_older_one(self):
        w = World(self)
        w.history([record(5), record(8, status="great")])
        self.assertEqual(w.check().returncode, 0)
        self.assertIsNone(w.health()["ci"])
        self.assertIn("could not be used", w.check().stdout)

    def test_unknown_keys_of_the_record_are_dropped(self):
        w = World(self)
        r = record(7, extra="x", platforms={"amd64": {"coverage": {"units": {"total": 9, "covered": 7, "x": 1}}, "other": 1}})
        w.history([r])
        self.assertEqual(w.check().returncode, 0)
        self.assertEqual(w.health()["ci"]["platforms"], {"amd64": {"coverage": {"units": {"total": 9, "covered": 7}}}})
        self.assertNotIn("extra", w.health()["ci"])

    def test_the_targets_are_the_declared_ones_so_a_different_matrix_is_held_to_its_own(self):
        # a repository without the Intel target declares three; the same step passes with exactly three pairs
        w = World(self, targets=TARGETS[:3])
        done = w.check()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual([p["target"] for p in w.health()["packages"]], TARGETS[:3])
        # and the four-target list over three built packages is refused: nothing is written
        w = World(self, targets=TARGETS[:3])
        done = w.check(TARGETS=",".join(TARGETS))
        self.assertNotEqual(done.returncode, 0)
        self.assertIn(archive_name(TARGETS[3]), done.stdout)
        self.assertFalse(w.written())

    def refused(self, w, text=None, **extra):
        done = w.check(**extra)
        self.assertNotEqual(done.returncode, 0, done.stdout)
        self.assertFalse(w.written())
        if text:
            self.assertIn(text, done.stdout)

    def test_a_release_that_is_not_exactly_the_declared_pairs_is_refused(self):
        w = World(self)
        (w.dist / archive_name(TARGETS[1])).unlink()
        self.refused(w, "missing")
        w = World(self)
        (w.dist / (archive_name(TARGETS[1]) + ".sha256")).unlink()
        self.refused(w, "missing")
        w = World(self)
        (w.dist / "stray.txt").write_text("x")
        self.refused(w, "unexpected")
        w = World(self)
        (w.dist / archive_name("riscv64gc-unknown-linux-gnu")).write_bytes(b"x")
        self.refused(w, "unexpected")

    def test_a_checksum_that_does_not_match_is_refused(self):
        digest = hashlib.sha256(b"other").hexdigest()
        for label, text in {"wrong digest": f"{digest}  {archive_name(TARGETS[0])}\n",
                            "wrong name": "{d}  " + archive_name(TARGETS[1]) + "\n",
                            "a path": "{d}  dist/" + archive_name(TARGETS[0]) + "\n",
                            "two lines": "{d}  " + archive_name(TARGETS[0]) + "\n" + "{d}  " + archive_name(TARGETS[0]) + "\n",
                            "no digest": archive_name(TARGETS[0]) + "\n",
                            "short digest": "abc  " + archive_name(TARGETS[0]) + "\n",
                            "empty": ""}.items():
            with self.subTest(label):
                w = World(self)
                real = hashlib.sha256((w.dist / archive_name(TARGETS[0])).read_bytes()).hexdigest()
                (w.dist / (archive_name(TARGETS[0]) + ".sha256")).write_text(text.replace("{d}", real) if "wrong digest" != label else text)
                self.refused(w)

    def test_an_archive_that_is_not_the_package_it_is_named_for_is_refused(self):
        cases = {
            "another target": dict(manifest={"target": TARGETS[1]}),
            "another version": dict(manifest={"version": "0.3.2"}),
            "another module": dict(manifest={"name": "other"}),
            "another neoc": dict(manifest={"neoc": "0.3.2"}),
            "another library": dict(manifest={"library": "neoc-demo.dll"}),
            "no abi": dict(manifest={"abi": None}),
            "a stray member": dict(members={"extra.sh": b"x"}),
            "no manifest": dict(members={"manifest.json": None}),
            "not a tarball": dict(raw=b"not gzip"),
        }
        for label, kwargs in cases.items():
            with self.subTest(label):
                w = World(self)
                make_archive(w.dist, TARGETS[0], **kwargs)
                self.refused(w)

    def test_the_checked_runtime_abi_and_spec_are_in_the_contract(self):
        w = World(self)
        self.assertEqual(w.check(SPEC="false").returncode, 0)
        self.assertEqual((w.health()["neoc"], w.health()["spec"]), (NEOC, False))
        w = World(self)
        make_archive(w.dist, TARGETS[1], manifest={"abi": "neoc-module/1 luau/741 mlua/0.12.2"})
        self.refused(w, "disagree on the module ABI")
        w = World(self)
        self.refused(w, SPEC="maybe")

    def test_a_link_in_dist_is_refused(self):
        w = World(self)
        victim = w.dist / archive_name(TARGETS[0])
        real = w.tmp / "real.tar.gz"
        shutil.move(victim, real)
        os.symlink(real, victim)
        self.refused(w, "not a regular file")

    def test_hostile_values_are_refused_and_never_reach_a_shell(self):
        for label, extra in {"name": dict(NAME="demo; touch pwned"), "version": dict(VERSION="0.3.3; touch pwned"),
                             "tag": dict(GITHUB_REF_NAME="v0.3.4"), "targets": dict(TARGETS="x86_64-unknown-linux-gnu;touch pwned"),
                             "duplicate target": dict(TARGETS=",".join(TARGETS + TARGETS[:1])),
                             "run id": dict(GITHUB_RUN_ID="1; touch pwned"), "huge run id": dict(GITHUB_RUN_ID=str(2 ** 53)),
                             "zero attempt": dict(GITHUB_RUN_ATTEMPT="0"), "repository": dict(GITHUB_REPOSITORY="owner/mod ule"),
                             "commit": dict(GITHUB_SHA="A" * 40)}.items():
            with self.subTest(label):
                w = World(self)
                self.refused(w, **extra)
                self.assertFalse((w.workspace / "pwned").exists())
        # the largest safe integer is accepted
        w = World(self)
        self.assertEqual(w.check(GITHUB_RUN_ID=str(2 ** 53 - 1)).returncode, 0)
        self.assertEqual(w.health()["release_run_id"], 2 ** 53 - 1)

    def test_a_hostile_history_is_data_only(self):
        w = World(self)
        w.history([record(7, jobs={"kit": "success"}, platforms={"amd64": {"timings": {"$(touch pwned)": 1.0}}})])
        self.assertEqual(w.check().returncode, 0)
        self.assertFalse((w.workspace / "pwned").exists())
        self.assertIn("$(touch pwned)", w.health()["ci"]["platforms"]["amd64"]["timings"])  # kept as a name, never run


@unittest.skipIf(WINDOWS, "runs the workflow's steps under bash on Linux")
class Attach(unittest.TestCase):
    """A tag's release is written once: complete sets are created, published binaries are never replaced."""

    def prepared(self, version=VERSION):
        w = World(self, version=version)
        w.history([record(7)])
        self.assertEqual(w.check().returncode, 0)
        return w

    def publish(self, w, published=None, state="uploaded", digests=True, tag=TAG):
        """The release as GitHub lists it: `published` maps asset names to the bytes it holds."""
        files = {p.name: p.read_bytes() for p in w.dist.iterdir()}
        files["neoc-health-v1.json"] = w.health_path().read_bytes()
        held = files if published is None else published
        (w.fixtures / "published").mkdir(exist_ok=True)
        assets = []
        for name, data in held.items():
            (w.fixtures / "published" / name).write_bytes(data)
            asset = {"name": name, "state": state, "size": len(data),
                     "content_type": "application/json" if name == "neoc-health-v1.json" else "application/gzip"}
            if digests:
                asset["digest"] = "sha256:" + hashlib.sha256(data).hexdigest()
            assets.append(asset)
        (w.fixtures / "release.json").write_text(json.dumps({"tag_name": tag, "prerelease": "-" in tag, "assets": assets}))

    def attach(self, w):
        return w.run(ATTACH, NEOC=NEOC, HEALTH=posix(w.health_path()))

    def args(self, w):
        path = w.fixtures / "release.args"
        return path.read_text().splitlines() if path.exists() else None

    def test_a_new_release_gets_the_complete_verified_set_with_the_json(self):
        w = self.prepared()
        done = self.attach(w)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        args = self.args(w)
        archives = [archive_name(t) + s for t in TARGETS for s in ("", ".sha256")]
        self.assertEqual((args[0], args[1]), ("create", TAG))
        self.assertEqual(sorted(a for a in args if a.startswith("dist/")), sorted(f"dist/{n}" for n in archives))
        self.assertEqual(args.count(posix(w.health_path())), 1)
        self.assertIn("--verify-tag", args)
        self.assertNotIn("--prerelease", args)
        self.assertNotIn("--clobber", args)
        self.assertNotIn("ci-metrics", " ".join(args))

    def test_a_beta_is_marked_as_a_prerelease_and_a_conflicting_existing_release_is_preserved(self):
        tag = "v0.3.4-beta.1"
        w = self.prepared(tag[1:])
        made = self.attach(w)
        self.assertEqual(made.returncode, 0, made.stdout + made.stderr)
        self.assertEqual(self.args(w).count("--prerelease"), 1)
        (w.fixtures / "release.args").unlink()
        path = w.fixtures / "release.json"
        original = json.dumps({"tag_name": tag, "prerelease": False, "assets": []})
        path.write_text(original)
        refused = self.attach(w)
        self.assertNotEqual(refused.returncode, 0)
        self.assertIn("prerelease", refused.stdout + refused.stderr)
        self.assertIsNone(self.args(w))
        self.assertEqual(path.read_text(), original)

    def test_an_existing_draft_is_preserved_including_when_tag_lookup_returns_404(self):
        for by_tag in (True, False):
            with self.subTest(by_tag=by_tag):
                w = self.prepared()
                if by_tag:
                    (w.fixtures / "release.json").write_text(json.dumps({"tag_name": TAG, "draft": True}))
                else:
                    (w.fixtures / "draft-tag").write_text(TAG + "\n")
                done = self.attach(w)
                self.assertNotEqual(done.returncode, 0)
                self.assertIn("inspect the existing draft", done.stdout + done.stderr)
                self.assertIsNone(self.args(w))

    def test_a_release_that_is_already_complete_is_left_alone(self):
        w = self.prepared()
        self.publish(w)
        done = self.attach(w)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIsNone(self.args(w))
        self.assertIn("nothing to upload", done.stdout)

    def published_files(self, w, **health_changes):
        files = {p.name: p.read_bytes() for p in w.dist.iterdir()}
        health = dict(w.health(), **health_changes)
        files["neoc-health-v1.json"] = json.dumps(health).encode()
        return files

    def test_a_complete_release_is_idempotent_when_the_rebuilt_bytes_differ(self):
        # Scenario: a rerun rebuilt the archives (tar.gz bytes vary); the release holds the first run's, and its JSON is the
        # first run's (another release run id and attempt)
        w = self.prepared()
        files = self.published_files(w, release_run_id=1, release_run_attempt=1, ci=None)
        for n in list(files):
            if n.endswith(".tar.gz"):
                files[n] = b"an earlier build of " + n.encode()
        self.publish(w, published=files)
        for digests in (True, False):
            with self.subTest(digests=digests):
                self.publish(w, published=files, digests=digests)
                done = self.attach(w)
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
                self.assertIsNone(self.args(w))
                self.assertIn("nothing to upload", done.stdout)
                downloads = [l for l in (w.fixtures / "gh.log").read_text().splitlines() if l.startswith("release download")]
                self.assertTrue(all("neoc-health-v1.json" in l for l in downloads), downloads)  # no rebuilt file is fetched or hashed

    def test_an_existing_health_asset_that_is_not_the_trusted_contract_is_rejected(self):
        bad = {
            "not json": lambda w, f: f.update({"neoc-health-v1.json": b"nope"}),
            "NaN": lambda w, f: f.update({"neoc-health-v1.json": b'{"schema": NaN}'}),
            "not an object": lambda w, f: f.update({"neoc-health-v1.json": b"[]"}),
            "no fields": lambda w, f: f.update({"neoc-health-v1.json": b'{"older": true}'}),
            "another commit": lambda w, f: f.update(self.published_files(w, commit="b" * 40)),
            "another repository": lambda w, f: f.update(self.published_files(w, repository="other/module")),
            "another version": lambda w, f: f.update(self.published_files(w, version="v0.3.2")),
            "another neoc": lambda w, f: f.update(self.published_files(w, neoc="0.3.2")),
            "another abi": lambda w, f: f.update(self.published_files(w, abi="neoc-module/1 luau/741 mlua/0.12.2")),
            "other packages": lambda w, f: f.update(self.published_files(w, packages=[])),
        }
        for label, change in bad.items():
            for partial in (False, True):  # the same refusal when a package is missing too: nothing is uploaded
                with self.subTest(label, partial=partial):
                    w = self.prepared()
                    files = self.published_files(w)
                    change(w, files)
                    if partial:
                        del files[archive_name(TARGETS[3])]
                    self.publish(w, published=files)
                    done = self.attach(w)
                    self.assertNotEqual(done.returncode, 0)
                    self.assertIn("neoc-health-v1.json", done.stdout)
                    self.assertIsNone(self.args(w))

    def test_an_existing_health_asset_with_the_wrong_type_size_or_state_is_rejected(self):
        for label, change in {"mime": lambda a: a.update(content_type="text/plain"), "empty": lambda a: a.update(size=0),
                              "too large": lambda a: a.update(size=(1 << 20) + 1), "state": lambda a: a.update(state="starter")}.items():
            with self.subTest(label):
                w = self.prepared()
                self.publish(w)
                release = json.loads((w.fixtures / "release.json").read_text())
                change(next(a for a in release["assets"] if a["name"] == "neoc-health-v1.json"))
                (w.fixtures / "release.json").write_text(json.dumps(release))
                done = self.attach(w)
                self.assertNotEqual(done.returncode, 0)
                self.assertIn("not an uploaded application/json asset", done.stdout)
                self.assertIsNone(self.args(w))

    def test_a_release_found_for_another_tag_is_refused(self):
        w = self.prepared()
        self.publish(w, tag="v0.3.2")
        done = self.attach(w)
        self.assertNotEqual(done.returncode, 0)
        self.assertIsNone(self.args(w))

    def test_a_missing_health_json_is_attached_to_an_otherwise_complete_release(self):
        w = self.prepared()
        files = {p.name: p.read_bytes() for p in w.dist.iterdir()}
        self.publish(w, published=files)
        done = self.attach(w)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.args(w)[:2], ["upload", TAG])
        self.assertEqual([a for a in self.args(w)[2:] if a.endswith(".json")], [posix(w.health_path())])

    def test_missing_assets_are_uploaded_alone_when_the_present_ones_match(self):
        w = self.prepared()
        files = {p.name: p.read_bytes() for p in w.dist.iterdir()}
        gone = [archive_name(TARGETS[3]), archive_name(TARGETS[3]) + ".sha256"]
        for name in gone:
            del files[name]
        for digests in (True, False):  # the second: a release whose assets carry no digest is checked by downloading them
            with self.subTest(digests=digests):
                (w.fixtures / "release.args").unlink(missing_ok=True)
                self.publish(w, published=files, digests=digests)
                done = self.attach(w)
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
                args = self.args(w)
                self.assertEqual(args[:2], ["upload", TAG])
                self.assertEqual(sorted(a for a in args[2:] if not a.startswith("--") and a != REPO), sorted([f"dist/{n}" for n in gone] + [posix(w.health_path())]))
                self.assertNotIn("--clobber", args)

    def test_a_present_binary_that_differs_is_never_replaced(self):
        for label, change in {"another digest": lambda f: f.update({archive_name(TARGETS[0]): b"another build"}),
                              "another checksum": lambda f: f.update({archive_name(TARGETS[0]) + ".sha256": b"0" * 64 + b"  x\n"})}.items():
            with self.subTest(label):
                w = self.prepared()
                files = {p.name: p.read_bytes() for p in w.dist.iterdir()}
                del files[archive_name(TARGETS[3])]  # and one is missing, so an upload would otherwise follow
                change(files)
                self.publish(w, published=files)
                done = self.attach(w)
                self.assertNotEqual(done.returncode, 0)
                self.assertIn("never replaced", done.stdout)
                self.assertIsNone(self.args(w))

    def test_an_asset_that_is_not_fully_uploaded_is_not_trusted_or_replaced(self):
        w = self.prepared()
        self.publish(w)
        release = json.loads((w.fixtures / "release.json").read_text())
        next(a for a in release["assets"] if a["name"] == archive_name(TARGETS[0]))["state"] = "starter"
        (w.fixtures / "release.json").write_text(json.dumps(release))
        done = self.attach(w)
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("not fully uploaded", done.stdout)
        self.assertIsNone(self.args(w))

    def test_a_release_that_cannot_be_read_is_not_created_over(self):
        w = self.prepared()
        (w.fixtures / "release-error").write_text("")
        done = self.attach(w)
        self.assertNotEqual(done.returncode, 0)
        self.assertIsNone(self.args(w))

    def test_the_step_never_clobbers(self):
        run = step(ATTACH, "publish")["run"]
        self.assertNotIn('"--clobber"', run)
        self.assertNotIn("${{", run)


class Toolchain(unittest.TestCase):
    """Both shared workflows build with the Rust the released NeoC pins, before any cargo runs, on any runner."""
    NAME = "Select NeoC's Rust toolchain"
    WORKFLOWS = (("native-module-release.yml", "package"), ("native-module-ci.yml", "macos"))

    def steps(self, workflow, job):
        text = (ROOT / ".github" / "workflows" / workflow).read_text(encoding="utf-8")
        return helpers.steps_of(helpers.job_lines(text, job))

    def test_it_runs_after_neoc_is_downloaded_and_before_any_cargo(self):
        for workflow, job in self.WORKFLOWS:
            with self.subTest(workflow):
                steps = self.steps(workflow, job)
                names = [s["name"] for s in steps]
                at = names.index(self.NAME)
                self.assertTrue(names[at - 1].startswith("Download neoc"), names)
                for later in steps[:at]:
                    self.assertNotIn("cargo", later["run"] or "")
                self.assertIn("raw.githubusercontent.com/flying-dice/neoc/$TAG/rust-toolchain.toml", steps[at]["run"])
                self.assertNotIn("${{", steps[at]["run"])

    def run_step(self, workflow, job, toolchain):
        tmp = Path(tempfile.mkdtemp(prefix="toolchain-"))
        self.addCleanup(shutil.rmtree, tmp, True)
        (tmp / "bin").mkdir()
        (tmp / "fixture.toml").write_text(toolchain)
        # curl copies the fixture to -o; rustup records what it was asked
        (tmp / "bin" / "curl").write_text('#!/usr/bin/env bash\nwhile [ $# -gt 0 ]; do [ "$1" = -o ] && out="$2"; case "$1" in http*) url="$1" ;; esac; shift; done\necho "$url" > "$FIX/url"; cp "$FIX/fixture.toml" "$out"\n', newline="\n")
        (tmp / "bin" / "rustup").write_text('#!/usr/bin/env bash\necho "$*" >> "$FIX/rustup"\n', newline="\n")
        for n in ("curl", "rustup"):
            (tmp / "bin" / n).chmod(0o755)
        env = dict(os.environ, PATH=f"{posix(tmp / 'bin')}:{os.environ['PATH']}", FIX=posix(tmp), RUNNER_TEMP=posix(tmp),
                   GITHUB_ENV=posix(tmp / "env"), TAG="v0.3.3")
        script = [s for s in self.steps(workflow, job) if s["name"] == self.NAME][0]["run"]
        done = subprocess.run([BASH, "-e", "-o", "pipefail", "-c", script], cwd=tmp, env=env, capture_output=True, text=True, timeout=60)
        read = lambda n: (tmp / n).read_text() if (tmp / n).exists() else ""
        return done, read("env"), read("rustup"), read("url")

    @unittest.skipIf(WINDOWS, "runs the workflow's steps under bash on Linux")
    def test_the_channel_of_the_neoc_tag_is_installed_minimal_and_selected(self):
        for workflow, job in self.WORKFLOWS:
            with self.subTest(workflow):
                done, env, rustup, url = self.run_step(workflow, job, '[toolchain]\nchannel = "1.100.0" # the pin\ncomponents = ["rustfmt", "clippy"]\nprofile = "minimal"\n')
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
                self.assertEqual(env, "RUSTUP_TOOLCHAIN=1.100.0\n")
                self.assertIn("toolchain install 1.100.0 --profile minimal", rustup)
                self.assertEqual(url.strip(), "https://raw.githubusercontent.com/flying-dice/neoc/v0.3.3/rust-toolchain.toml")

    @unittest.skipIf(WINDOWS, "runs the workflow's steps under bash on Linux")
    def test_a_channel_that_is_not_one_numeric_version_is_refused_before_rustup(self):
        for label, text in {"stable": '[toolchain]\nchannel = "stable"\n', "two parts": '[toolchain]\nchannel = "1.100"\n',
                            "suffix": '[toolchain]\nchannel = "1.100.0; echo x"\n', "dated": '[toolchain]\nchannel = "nightly-2026-01-01"\n',
                            "twice": '[toolchain]\nchannel = "1.100.0"\nchannel = "1.99.0"\n',
                            "other section": '[other]\nchannel = "1.100.0"\n', "none": '[toolchain]\nprofile = "minimal"\n', "empty": ""}.items():
            with self.subTest(label):
                done, env, rustup, _ = self.run_step("native-module-release.yml", "package", text)
                self.assertNotEqual(done.returncode, 0)
                self.assertEqual((env, rustup), ("", ""))


class Wiring(unittest.TestCase):
    """What the workflow file promises, without running it."""

    def test_the_publish_job_attaches_after_package_on_a_tag_and_only_it_writes(self):
        text = workflow_text()
        job = "\n".join(helpers.job_lines(text, "publish"))
        self.assertIn("needs: [pins, package]", job)
        self.assertIn("if: github.ref_type == 'tag' && inputs.publish", job)
        self.assertIn("permissions:\n      contents: write", job)
        self.assertNotIn("actions/checkout", job)
        self.assertNotIn("actions: ", job)  # no extra right is asked for: contents covers the history read
        for other in ("pins", "package"):
            self.assertNotIn("write", "\n".join(helpers.job_lines(text, other)).split("steps:")[0])

    def test_values_reach_the_publish_scripts_only_through_the_environment(self):
        for name in (CHECK, ATTACH):
            s = step(name, "publish")
            self.assertNotIn("${{", s["run"], name)
            self.assertNotIn("neoc-health-v1.json\n          PY", s["run"])
        self.assertIn("python3 -I - <<'PY'", step(CHECK, "publish")["run"])
        body = "\n".join(step(CHECK, "publish")["lines"])
        for key in ("NAME", "VERSION", "NEOC", "TARGETS"):
            self.assertIn(f"{key}: ${{{{ needs.pins.outputs.", body)
        self.assertIn("TARGETS: ${{ needs.pins.outputs.targets }}", body)
        self.assertNotIn("secrets.", workflow_text())

    @unittest.skipIf(WINDOWS, "runs the hosted shell script")
    def test_referenced_workflows_may_report_a_commit_sha_without_a_ref(self):
        tmp = Path(tempfile.mkdtemp(prefix="release-workflow-sha-"))
        self.addCleanup(shutil.rmtree, tmp, True)
        gh = tmp / "gh"
        gh.write_text('#!/bin/sh\ncat "$RUN_JSON"\n')
        gh.chmod(0o755)
        response = tmp / "run.json"
        env = dict(os.environ, PATH=f"{tmp}:{os.environ['PATH']}", TAG=SHA, RUN_JSON=str(response),
                   GITHUB_REPOSITORY=REPO, GITHUB_RUN_ID="12")
        script = step("This workflow is NeoC ${{ steps.resolve.outputs.tag }}", "pins")["run"]
        path = f"flying-dice/neoc/.github/workflows/native-module-release.yml@{SHA}"
        for actual, expected in [(SHA, 0), ("b"*40, 1)]:
            response.write_text(json.dumps({"referenced_workflows": [{"path": path, "sha": actual}]}))
            done = subprocess.run([BASH, "-e", "-c", script], cwd=tmp, env=env, capture_output=True, text=True)
            self.assertEqual(done.returncode, expected, done.stdout + done.stderr)

    def test_the_package_matrix_and_the_checked_targets_are_one_declaration(self):
        text = workflow_text()
        package = "\n".join(helpers.job_lines(text, "package"))
        self.assertIn("matrix: ${{ fromJSON(needs.pins.outputs.matrix) }}", package)
        self.assertNotIn("include:", package)
        pins = "\n".join(helpers.job_lines(text, "pins"))
        for key in ("matrix", "targets"):
            self.assertIn(f"{key}: ${{{{ steps.resolve.outputs.{key} }}}}", pins)

    @unittest.skipIf(WINDOWS or subprocess.run(["python3", "-c", "import tomllib"], capture_output=True).returncode != 0,
                     "runs the pins step under bash on Linux, with the Python 3.11+ the hosted runner has (tomllib)")
    def test_the_pins_job_declares_what_is_built(self):
        tmp = Path(tempfile.mkdtemp(prefix="release-pins-"))
        self.addCleanup(shutil.rmtree, tmp, True)
        (tmp / "bench").mkdir()
        (tmp / "bench" / "kit.toml").write_text(f'[module]\nname = "{NAME}"\n')
        (tmp / "types").mkdir()
        (tmp / "types" / f"{NAME}.d.luau").write_text("declare")
        (tmp / "bin").mkdir()
        (tmp / "bin" / "cargo").write_text(FAKE_CARGO, newline="\n")
        (tmp / "bin" / "cargo").chmod(0o755)
        out = tmp / "output"
        env = dict(os.environ, PATH=f"{posix(tmp / 'bin')}:{os.environ['PATH']}", GITHUB_OUTPUT=posix(out), GITHUB_REF_TYPE="tag",
                   GITHUB_REF_NAME=TAG, NEOC=NEOC, CONFIG="bench/kit.toml", TYPES="", KIT_IMAGE="ghcr.io/flying-dice/neoc-module-kit")
        done = subprocess.run([BASH, "-e", "-c", step("Resolve the NeoC release and the module", "pins")["run"]], cwd=tmp, env=env,
                              capture_output=True, text=True, timeout=60)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        outputs = dict(l.split("=", 1) for l in out.read_text().splitlines())
        matrix = json.loads(outputs["matrix"])
        self.assertEqual(list(matrix), ["include"])
        declared = TARGETS[:3]  # Linux amd64 and arm64, macOS arm64: no Intel Macs
        self.assertEqual([t["target"] for t in matrix["include"]], declared)
        self.assertEqual(outputs["targets"].split(","), declared)  # the publish job checks the very targets the matrix builds
        self.assertTrue(all(set(t) == {"target", "runner", "ext"} for t in matrix["include"]))
        self.assertEqual({t["target"]: t["ext"] for t in matrix["include"]}, {t: "dylib" if "apple" in t else "so" for t in declared})

    @unittest.skipUnless(importlib.util.find_spec("tomllib"), "the hosted runner uses Python 3.11+")
    def test_bare_scaffolds_pin_the_sdk_and_release_runner_to_the_same_revision(self):
        tmp = Path(tempfile.mkdtemp(prefix="release-dev-sdk-"))
        self.addCleanup(shutil.rmtree, tmp, True)
        (tmp / "bench").mkdir()
        (tmp / "types").mkdir()
        (tmp / "src").mkdir()
        (tmp / "src" / "lib.rs").touch()
        (tmp / "types" / f"{NAME}.d.luau").touch()
        (tmp / "bench" / "kit.toml").write_text(f'[module]\nname = "{NAME}"\npath = ".."\n')
        (tmp / "Cargo.toml").write_text(f'[package]\nname = "{NAME}"\nversion = "{VERSION}"\n')
        (tmp / "Cargo.lock").write_text(
            f'[[package]]\nname = "neoc-module"\nversion = "{NEOC}"\n'
            f'source = "git+https://github.com/flying-dice/neoc?rev={SHA}#{SHA}"\n'
        )
        out = tmp / "output"
        env = dict(os.environ, GITHUB_OUTPUT=str(out), GITHUB_REF_TYPE="tag", GITHUB_REF_NAME=TAG,
                   NEOC=NEOC, CONFIG="bench/kit.toml", TYPES="", KIT_IMAGE="ghcr.io/flying-dice/neoc-module-kit")
        # Run the workflow's Python body directly so Windows workers can exercise the input checks too.
        run = step("Resolve the NeoC release and the module", "pins")["run"]
        script = run.split("<<'PY'\n", 1)[1].rsplit("\nPY", 1)[0]
        for revision, strict, success in [(SHA, "false", True), ("edge", "false", False),
                                           ("b" * 40, "false", False), (SHA, "true", False)]:
            with self.subTest(revision=revision, strict=strict):
                done = subprocess.run([sys.executable, "-I", "-c", script], cwd=tmp,
                                      env=dict(env, SOURCE_REVISION=revision, KIT_STRICT=strict),
                                      capture_output=True, text=True, timeout=60)
                self.assertEqual(done.returncode == 0, success, done.stdout + done.stderr)
                if success:
                    self.assertIn(f"tag={SHA}", out.read_text().splitlines())


if __name__ == "__main__":
    unittest.main(verbosity=2)
