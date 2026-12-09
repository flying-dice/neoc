#!/usr/bin/env python3
"""Acceptance checks for the native-module-ci.yml metrics publisher (story 029, criteria 9 to 14).

The publisher keeps the run history on the `metrics` branch (history.json, latest.json: no dashboard SVG) and uploads each
run's own record as the `native-module-metrics` workflow artifact; the release workflow's health JSON is checked by
scripts/native-module-release-health.test.py.

The publisher's own `run:` blocks are cut out of the workflow and run, unchanged, under bash against:

  * a fake `gh` that serves fixtures for one workflow run (run, jobs, artifacts, artifact zips),
  * a local bare repository standing in for the caller's GitHub repository (`metrics` branch),
  * a `neoc` that is either the real renderer (set NEOC_BIN and METRICS_RENDERER_DIR, see below) or a small fake.

Nothing leaves the machine and nothing is mutated outside a temporary directory. Standard library only.

    python3 -I scripts/native-module-metrics.test.py

For the real renderer: NEOC_BIN is a NeoC v0.3.0 linux binary, METRICS_RENDERER_DIR a checkout of the
flying-dice/neoc-ci-metrics commit the workflow pins. The stale-run check needs them; the rest runs either way.
Needs bash and git (Git Bash on Windows). Run it where the CI runs it (Linux) for the faithful result.
"""
import io
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = Path(os.environ.get("NATIVE_MODULE_CI") or ROOT / ".github" / "workflows" / "native-module-ci.yml")
NEOC_BIN = os.environ.get("NEOC_BIN")
RENDERER = os.environ.get("METRICS_RENDERER_DIR")
REAL = bool(NEOC_BIN and RENDERER)
BASH = shutil.which("bash") or "bash"
REPO = "owner/module"
SHA = "a" * 40
FINGERPRINT = "b" * 64
COVERAGE = "feature coverage (3 neoc processes): 79/79 lines of src/ ran (100.00%), regions 1/2 (not gated): pass\n"
UNITS = "unit coverage: 70/79 lines of src/ ran\n"
BENCH = {"operations": {"decode": {"neoc": {"times": [0.00002, 0.00004]}, "lute": {"times": [1.0]}}, "skipped": {"neoc": {"error": "not measured"}}}}


def posix(path):
    return Path(path).as_posix()


def workflow_text():
    return WORKFLOW.read_text(encoding="utf-8")


def job_lines(text, job):
    """The lines of one job of the workflow (a key at two spaces under `jobs:`)."""
    lines = text.splitlines()
    start = lines.index(f"  {job}:", lines.index("jobs:"))
    end = next((i for i in range(start + 1, len(lines)) if re.match(r"  \S", lines[i])), len(lines))
    return lines[start:end]


def steps_of(lines):
    """Split a job into steps: dicts with the step's lines, name, id, if, and the dedented `run:` script."""
    at = lines.index("    steps:")
    steps, current = [], None
    for line in lines[at + 1:]:
        if line.startswith("      - "):
            current = {"lines": []}
            steps.append(current)
        if current is not None:
            current["lines"].append(line)
    for step in steps:
        body = step["lines"]
        for key in ("name", "id", "if", "uses", "continue-on-error"):
            match = next((re.match(rf"^(?:      - |        ){key}: (.+)$", l) for l in body if re.match(rf"^(?:      - |        ){key}: ", l)), None)
            step[key] = match[1] if match else None
        run = next((i for i, l in enumerate(body) if l == "        run: |"), None)
        step["run"] = None
        if run is not None:
            end = next((i for i in range(run + 1, len(body)) if body[i].strip() and not body[i].startswith(" " * 10)), len(body))  # a comment before the next step ends the script
            script = [l[10:] if l.strip() else "" for l in body[run + 1:end]]
            step["run"] = "\n".join(script) + "\n"
    return steps


def step(name, job="publish-metrics"):
    found = [s for s in steps_of(job_lines(workflow_text(), job)) if s["name"] == name]
    assert len(found) == 1, name
    return found[0]


def make_zip(files):
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as z:
        for name, content in files.items():
            z.writestr(name, content)
    return buffer.getvalue()


def good_files(**overrides):
    files = {"bench.json": json.dumps(BENCH), "coverage-features.txt": COVERAGE, "coverage-units.txt": UNITS,
             "meta.json": json.dumps({"fingerprint": FINGERPRINT, "extra": "dropped"})}
    files.update(overrides)
    return files


FAKE_GH = r'''#!/usr/bin/env bash
# Serves one run's API data from $FIXTURES. Anything it does not know fails, as a missing permission would.
[ "$1" = auth ] && exit 0
[ "$1" = api ] || exit 64
shift
headers=""
while [ "$1" = --paginate ] || [ "$1" = -H ]; do
  [ "$1" = -H ] && { headers="$headers|$2"; shift; }
  shift
done
echo "${1%%\?*}$headers" >> "$FIXTURES/../gh-calls.log"
case "$1" in
  repos/owner/module/actions/runs/*/jobs\?filter=all*) f=jobs.json ;;
  repos/owner/module/actions/runs/*/jobs*) echo "fake gh: the attempt's own job list leaves out jobs a rerun did not repeat" >&2; exit 1 ;;
  repos/owner/module/actions/runs/*/artifacts*) f=artifacts.json ;;
  repos/owner/module/actions/runs/[0-9]*) f=run.json ;;
  repos/owner/module/actions/artifacts/*/zip) f=zip-$(basename "$(dirname "$1")") ;;
  *) echo "fake gh: unexpected $1" >&2; exit 1 ;;
esac
# eventual visibility: the first N reads of a document are served from its stale-<document> copy
if [ -f "$FIXTURES/stale-$f.count" ]; then
  left=$(cat "$FIXTURES/stale-$f.count")
  if [ "$left" -gt 0 ]; then echo $((left - 1)) > "$FIXTURES/stale-$f.count"; f="stale-$f"; fi
fi
[ -f "$FIXTURES/$f" ] || { echo "fake gh: HTTP 404 $1" >&2; exit 1; }
[ ! -f "$FIXTURES/forbidden" ] || { echo "fake gh: HTTP 403 Resource not accessible by integration" >&2; exit 1; }
cat "$FIXTURES/$f"
'''

FAKE_NEOC = r'''#!/usr/bin/env bash
# `neoc run main.luau` inside the publisher: records the environment it was handed, then renders. The publisher runs
# it under `env -i`, so what it needs (the real binary, how to run the fake) is read from files next to this script.
dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
. "$dir/config.sh"
[ -z "$SYS_ROOT" ] || export SYSTEMROOT="$SYS_ROOT"
"$PY" -I "$dir/neoc_hook.py" "$dir" "$@" || exit $?
if [ -n "$REAL_NEOC" ]; then exec "$REAL_NEOC" "$@"; fi
exec "$PY" -I "$dir/neoc_fake.py" "$dir" "$@"
'''

HOOK = r'''
import json, os, subprocess, sys
here = sys.argv[1]
count = os.path.join(here, "calls")
n = int(open(count).read()) + 1 if os.path.exists(count) else 1
open(count, "w").write(str(n))
open(os.path.join(here, f"env-{n}.json"), "w").write(json.dumps(sorted(os.environ)))
if sys.argv[2:] != ["run", "main.luau"]:
    sys.exit("unexpected arguments: %r" % sys.argv[2:])
race = os.path.join(here, "race.json")
if n == 1 and os.path.exists(race):
    # another run publishes between this run's fetch and push
    cfg = json.load(open(race))
    work = os.path.join(here, "racer")
    subprocess.run(["git", "clone", "-q", "-b", "metrics", cfg["remote"], work], check=True)
    history = json.load(open(os.path.join(work, "history.json")))
    history.append(dict(run_id=cfg["run_id"], run_number=cfg["run_id"], attempt=1, status="success", jobs={}, platforms={}))
    open(os.path.join(work, "history.json"), "w").write(json.dumps(history))
    subprocess.run(["git", "-C", work, "add", "history.json"], check=True)
    subprocess.run(["git", "-C", work, "-c", "user.name=r", "-c", "user.email=r@x", "commit", "-qm", "racer"], check=True)
    subprocess.run(["git", "-C", work, "push", "-q", "origin", "HEAD:refs/heads/metrics"], check=True)
'''

FAKE = r'''
import json, os, re, sys
env = os.environ
out = env["METRICS_OUTPUT"]
root = env["METRICS_REPORTS"]
attempt = int(env["GITHUB_RUN_ATTEMPT"])
old = json.load(open(out + "/history.json")) if os.path.exists(out + "/history.json") else []
def platform(folder):
    found = {}
    def lines(name):
        path = f"{folder}/{name}"
        match = re.search(r": (\d+)/(\d+) lines", open(path).read()) if os.path.exists(path) else None
        return {"total": int(match[2]), "covered": int(match[1])} if match else None
    coverage = {k: v for k, v in (("features", lines("coverage-features.txt")), ("units", lines("coverage-units.txt"))) if v}
    if coverage:
        found["coverage"] = coverage
    if os.path.exists(f"{folder}/bench.json"):
        found["timings"] = {n: e["neoc"]["times"][0] for n, e in json.load(open(f"{folder}/bench.json"))["operations"].items()}
    if os.path.exists(f"{folder}/meta.json"):
        found["fingerprint"] = json.load(open(f"{folder}/meta.json"))["fingerprint"]
    return found
platforms = {a: platform(f"{root}/metrics-{a}-{attempt}") for a in ("amd64", "arm64") if os.path.isdir(f"{root}/metrics-{a}-{attempt}")}
jobs = json.load(open(root + "/jobs.json")) if os.path.exists(root + "/jobs.json") else []
record = dict(run_id=int(env["GITHUB_RUN_ID"]), run_number=int(env["GITHUB_RUN_NUMBER"]), attempt=attempt, runtime=env["METRICS_RUNTIME"],
              status=env["METRICS_STATUS"], date=env["METRICS_DATE"], commit=env["GITHUB_SHA"], jobs={j["name"]: j["conclusion"] for j in jobs}, platforms=platforms)
by = {h["run_id"]: h for h in old}
if record["run_id"] not in by or attempt >= by[record["run_id"]]["attempt"]:
    by[record["run_id"]] = record
history = sorted(by.values(), key=lambda h: (h["run_number"], h["run_id"]))
for name, data in (("history.json", history), ("latest.json", history[-1])):
    open(f"{out}/{name}", "w").write(json.dumps(data, indent=1) + "\n")
for name in ("dashboard.light.svg", "dashboard.dark.svg"):
    open(f"{out}/{name}", "w").write("<svg/>")
'''


class World:
    """One workflow run on main, its API data, its artifacts and the caller's `metrics` remote."""

    def __init__(self, case, run_id=1001, attempt=1, run_number=None):
        self.tmp = Path(tempfile.mkdtemp(prefix="metrics-test-"))
        case.addCleanup(shutil.rmtree, self.tmp, True)
        self.run_id, self.attempt, self.run_number = run_id, attempt, run_number or run_id
        self.fixtures = self.tmp / "fixtures"
        self.bin = self.tmp / "bin"
        self.temp = self.tmp / "runner-temp"
        self.remote = self.tmp / "remote.git"
        for d in (self.fixtures, self.bin, self.temp):
            d.mkdir()
        subprocess.run(["git", "init", "-q", "--bare", "-b", "main", str(self.remote)], check=True)
        self.gitconfig = self.tmp / "gitconfig"
        self.gitconfig.write_text(f'[url "{posix(self.remote)}"]\n\tinsteadOf = https://github.com/{REPO}.git\n[init]\n\tdefaultBranch = main\n')
        self.artifacts = []
        self.next_artifact = 500
        self.write("run.json", self.run_json())
        self.job_list = []
        for name in ("one NeoC version", "kit (linux/amd64)", "kit (linux/arm64)"):
            self.add_job(name, attempt)
        self.add_job("publish metrics", attempt, conclusion=None, status="in_progress")
        self.write("artifacts.json", {"total_count": 0, "artifacts": []})
        self.install(self.bin / "gh", FAKE_GH)
        self.install(self.bin / "sleep", "#!/usr/bin/env bash\nexit 0\n")  # the retry back-off, not under test
        self.install(self.bin / "neoc", FAKE_NEOC)
        (self.bin / "neoc_hook.py").write_text(HOOK)
        (self.bin / "neoc_fake.py").write_text(FAKE)
        (self.bin / "config.sh").write_text(f'PY="{posix(sys.executable)}"\nSYS_ROOT="{os.environ.get("SYSTEMROOT", "")}"\nREAL_NEOC="{posix(NEOC_BIN) if REAL else ""}"\n')
        self.renderer = self.tmp / "renderer"
        self.renderer.mkdir()
        if REAL:
            shutil.copytree(RENDERER, self.renderer, dirs_exist_ok=True, ignore=shutil.ignore_patterns(".git"))
        else:
            (self.renderer / "main.luau").write_text("-- the fake neoc does not read this\n")

    def install(self, path, text):
        path.write_text(text, newline="\n")
        path.chmod(path.stat().st_mode | stat.S_IEXEC)

    def add_job(self, name, attempt, conclusion="success", upload="success", status="completed", caller="ci", copy_of=None):
        """A job of the run as `jobs?filter=all` lists it: every attempt's, with the steps a kit job's upload shows.

        A genuine execution has timestamps of its own. `copy_of=<attempt>` is what GitHub lists under a rerun's attempt for
        a job it did not repeat: a new id and run_attempt, the original execution's timestamps, conclusion and steps."""
        full = f"{caller} / {name}" if caller else name
        self.next_job = getattr(self, "next_job", 0) + 1
        if copy_of is not None:
            original = next(j for j in self.job_list if j["name"] == full and j["run_attempt"] == copy_of)
            job = dict(original, id=self.next_job, run_attempt=attempt)
        else:
            steps = [{"name": "Spec and bench", "conclusion": conclusion}]
            if name.startswith("kit ("):
                steps.append({"name": "Upload dashboard metrics", "conclusion": upload})
            at = lambda n: f"2026-12-09T02:{n // 60 % 60:02d}:{n % 60:02d}Z"
            job = {"id": self.next_job, "name": full, "run_attempt": attempt, "status": status, "conclusion": conclusion, "steps": steps,
                   "started_at": at(2 * self.next_job), "completed_at": at(2 * self.next_job + 1) if status == "completed" else None}
        self.job_list.append(job)
        self.write("jobs.json", {"total_count": len(self.job_list), "jobs": self.job_list})

    def set_jobs(self, *jobs):
        self.job_list = []
        for job in jobs:
            self.add_job(*job[:2], **(job[2] if len(job) > 2 else {}))

    def write(self, name, data):
        (self.fixtures / name).write_text(json.dumps(data))

    def run_json(self, **overrides):
        run = {"id": self.run_id, "head_sha": SHA, "head_branch": "main", "event": "push", "run_attempt": self.attempt,
               "created_at": "2026-12-09T01:00:00Z"}
        run.update(overrides)
        return run

    def add_artifact(self, arch, files=None, archive=None, attempt=None, run_id=None, sha=SHA, expired=False, name=None, size=None):
        archive = archive if archive is not None else make_zip(files if files is not None else good_files())
        self.next_artifact += 1
        self.artifacts.append({"id": self.next_artifact, "name": name or f"metrics-{arch}-{attempt or self.attempt}", "expired": expired,
                               "size_in_bytes": size if size is not None else len(archive),
                               "workflow_run": {"id": run_id or self.run_id, "head_sha": sha}})
        (self.fixtures / f"zip-{self.next_artifact}").write_bytes(archive)
        self.write("artifacts.json", {"total_count": len(self.artifacts), "artifacts": self.artifacts})

    def env(self, **extra):
        env = {k: v for k, v in os.environ.items() if k in ("SYSTEMROOT", "TEMP", "TMP", "USERPROFILE", "LANG")}
        path = os.environ["PATH"]
        env.update(PATH=f"{posix(self.bin)}:{path}", HOME=posix(self.tmp), GIT_CONFIG_GLOBAL=posix(self.gitconfig),
                   GIT_TERMINAL_PROMPT="0", GITHUB_REPOSITORY=REPO, GITHUB_RUN_ID=str(self.run_id), GITHUB_SHA=SHA,
                   GITHUB_RUN_ATTEMPT=str(self.attempt), GITHUB_RUN_NUMBER=str(self.run_number), RUNNER_TEMP=posix(self.temp),
                   GITHUB_OUTPUT=posix(self.tmp / "output"), FIXTURES=posix(self.fixtures), GH_TOKEN="secret-token", GITHUB_TOKEN="secret-token",
                   LOOKUP_BACKOFF="0")  # the lookup's back-off is never really waited for in a test
        env.update(extra)
        return env

    def run_step(self, name, cwd=None, **extra_env):
        script = step(name)["run"]
        extra_env.setdefault("REPORTS", posix(self.temp / "metrics-reports"))
        return subprocess.run([BASH, "-e", "-o", "pipefail", "-c", script], cwd=cwd or self.tmp, env=self.env(**extra_env),
                              capture_output=True, text=True, timeout=120)

    def verify(self, **extra):
        return self.run_step("Verify this attempt and gather its metrics", **extra)

    def outputs(self):
        path = self.tmp / "output"
        return dict(l.split("=", 1) for l in path.read_text().splitlines()) if path.exists() else {}

    def publish(self, neoc="0.3.0", date="2026-12-09T01:00:00Z"):
        # what the workflow wires from the verify step's outputs
        return self.run_step("Render and publish the metrics history", cwd=self.renderer, NEOC=neoc, METRICS_DATE=self.outputs().get("date", date),
                             METRICS_STATUS=self.outputs().get("status", ""))

    def reports(self):
        return self.temp / "metrics-reports"

    def branch_file(self, name):
        shown = subprocess.run(["git", "-C", str(self.remote), "show", f"metrics:{name}"], capture_output=True, text=True)
        return shown.stdout if shown.returncode == 0 else None

    def history(self):
        return json.loads(self.branch_file("history.json"))

    def branch_files(self):
        shown = subprocess.run(["git", "-C", str(self.remote), "ls-tree", "-r", "--name-only", "metrics"], capture_output=True, text=True)
        return sorted(shown.stdout.split())

    def snapshot(self, **extra):
        """The publisher's snapshot step, run after `publish()` as the workflow wires it; the artifact it leaves, if any."""
        done = self.run_step("Extract this run's snapshot", **extra)
        path = self.temp / "native-module-metrics" / "native-module-metrics.json"
        return done, (json.loads(path.read_text()) if path.exists() else None)

    def commits(self):
        return subprocess.run(["git", "-C", str(self.remote), "log", "--format=%s", "metrics"], capture_output=True, text=True).stdout.splitlines()

    def neoc_env(self, n=1):
        return json.loads((self.bin / f"env-{n}.json").read_text())


class Workflow(unittest.TestCase):
    """Criteria 9 to 11 and 13: what the workflow file itself promises."""

    def test_collection_upload_and_publisher_share_one_condition(self):
        # Scenario: metrics are collected, uploaded and published in the same context
        found = [l.strip() for l in workflow_text().splitlines() if "inputs.publish-metrics" in l and l.strip().startswith("if:")]
        self.assertEqual(len(found), 3, found)
        conditions = {re.sub(r"^if: \$\{\{ !cancelled\(\) && (.+) \}\}$", r"\1", l) for l in found}
        self.assertEqual(len(conditions), 1, found)
        self.assertEqual(conditions.pop(), "inputs.publish-metrics && github.ref == 'refs/heads/main' && (github.event_name == 'push' || github.event_name == 'workflow_dispatch')")

    def test_collection_upload_and_publisher_cannot_change_the_verdict(self):
        # Scenario: a failure collecting, uploading or publishing metrics leaves pins, linux and macos as they were
        text = workflow_text()
        linux = steps_of(job_lines(text, "linux"))
        metrics = [s for s in linux if "publish-metrics" in "\n".join(s["lines"])]
        self.assertEqual(len(metrics), 2)
        for s in metrics:
            self.assertEqual(s["continue-on-error"], "true", s["name"] or s["uses"])
        self.assertIn("    continue-on-error: true", job_lines(text, "publish-metrics"))
        # the status it records is the verdict over the retained validation jobs of every attempt, never this attempt's
        # replacement jobs alone (a rerun of the publisher, or of some jobs, leaves the other jobs' results in place)
        status = next(l for l in job_lines(text, "publish-metrics") if "METRICS_STATUS:" in l)
        self.assertIn("steps.verify.outputs.status", status)
        self.assertNotIn("needs.", status)
        # only the raw report is replaced on a rerun; the metrics artifact is named by attempt and never overwritten
        uploads = {s["name"] or s["uses"]: "\n".join(s["lines"]) for s in linux if s["uses"] and s["uses"].startswith("actions/upload-artifact")}
        self.assertEqual(sorted(uploads), ["Upload dashboard metrics", "actions/upload-artifact@v7"])
        self.assertIn("overwrite: true", uploads["actions/upload-artifact@v7"])
        self.assertIn("name: bench-${{ needs.pins.outputs.name }}-linux-${{ matrix.arch }}", uploads["actions/upload-artifact@v7"])
        self.assertNotIn("overwrite", uploads["Upload dashboard metrics"])
        # metrics reports live as long as a rerun can happen (30 days); the raw bench report keeps the default policy
        self.assertRegex(uploads["Upload dashboard metrics"], r"(?m)retention-days: 30$")
        self.assertNotIn("retention-days", uploads["actions/upload-artifact@v7"])
        self.assertIn("name: metrics-${{ matrix.arch }}-${{ github.run_attempt }}", uploads["Upload dashboard metrics"])

    def test_the_renderer_runtime_is_pinned_by_bytes_not_by_the_release(self):
        # Scenario: the renderer's NeoC is the exact v0.3.0 binary whose digest is written here
        install = step("Install the renderer's NeoC runtime")["run"]
        self.assertIn("04fb533a7757a06a572a639070a9e9f494f8e56f890d87ac0bedccfa3ed8b4a4  neoc", install)
        self.assertIn("sha256sum -c -", install)
        self.assertIn("releases/download/v0.3.0/neoc-x86_64-unknown-linux-gnu", install)
        self.assertNotIn("SHA256SUMS", install)  # a checksum list fetched from the same mutable release proves nothing

    def test_no_job_asks_for_a_permission_a_caller_may_not_grant(self):
        # Scenario: a read-only caller that did not opt in still starts
        text = workflow_text()
        for job in ("pins", "publish-metrics"):
            self.assertFalse([l for l in job_lines(text, job) if l.strip().startswith("permissions:")], job)
        for job in ("linux", "macos"):
            block = "\n".join(job_lines(text, job))
            self.assertIn("permissions:\n      contents: read\n", block + "\n")
            self.assertNotIn("write", block.split("steps:")[0])
        self.assertFalse([l for l in text.splitlines() if re.match(r"permissions:|  permissions:", l) and "contents: write" in l])

    def test_the_publisher_never_checks_out_or_runs_caller_code(self):
        # Scenario: the writer runs only the pinned renderer
        steps = steps_of(job_lines(workflow_text(), "publish-metrics"))
        checkouts = [s for s in steps if s["uses"] and s["uses"].startswith("actions/checkout")]
        self.assertEqual(len(checkouts), 1)
        body = "\n".join(checkouts[0]["lines"])
        self.assertIn("repository: flying-dice/neoc-ci-metrics", body)
        self.assertRegex(body, r"ref: [0-9a-f]{40}\n")
        self.assertIn("persist-credentials: false", body)
        render = step("Render and publish the metrics history")["run"]
        self.assertRegex(render, r"env -i PATH=\"\$PATH\"[^\n]*\\\n(?:[^\n]*\\\n)*[^\n]*neoc run main\.luau")
        invocation = render[render.index("env -i"):render.index("neoc run main.luau")]
        self.assertNotIn("TOKEN", invocation)

    def test_publication_is_never_forced(self):
        # Scenario: publication is a non-force push
        render = step("Render and publish the metrics history")["run"]
        self.assertIn("git -C \"$dest\" push origin HEAD:refs/heads/metrics", render)
        self.assertNotRegex(render, r"push[^\n]*(--force|-f\b|\+|--mirror|--delete)")


class Collect(unittest.TestCase):
    """Criterion 10: the kit job's collection reads only canonical, in-workspace reports and never blocks validation."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="metrics-collect-"))
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.workspace, self.outside, self.temp, self.bin = (self.tmp / n for n in ("workspace", "outside", "runner-temp", "bin"))
        for d in (self.workspace / "bench", self.outside, self.temp, self.bin):
            d.mkdir(parents=True)
        (self.workspace / "bench" / "kit.toml").write_text("[module]\n")
        self.gitconfig = self.tmp / "gitconfig"
        self.gitconfig.write_text("[user]\n\tname = t\n\temail = t@x\n[init]\n\tdefaultBranch = main\n")
        self.env = dict(os.environ, GIT_CONFIG_GLOBAL=posix(self.gitconfig))
        subprocess.run(["git", "init", "-q", str(self.workspace)], check=True, env=self.env)
        subprocess.run(["git", "-C", str(self.workspace), "add", "."], check=True, env=self.env)
        subprocess.run(["git", "-C", str(self.workspace), "commit", "-qm", "x"], check=True, env=self.env)
        # the kit image and jq are not under test
        (self.bin / "docker").write_text("#!/usr/bin/env bash\necho sha256:image\n")
        (self.bin / "jq").write_text("#!/usr/bin/env bash\nprintf '{\"fingerprint\":\"%s\"}\\n' \"$3\"\n")
        for name in ("docker", "jq"):
            (self.bin / name).chmod(0o755)
        for name in ("bench.json", "coverage-features.txt", "coverage-units.txt"):
            (self.outside / name).write_text("SECRET " + name)

    def collect(self, out="bench/out"):
        script = step("Collect lightweight dashboard reports", job="linux")["run"]
        env = dict(self.env, PATH=f"{posix(self.bin)}:{os.environ['PATH']}", OUT=out, ARCH="amd64", KIT_CONFIG="bench/kit.toml", SPEC_ARGS="",
                   IMAGE="img", GITHUB_WORKSPACE=posix(self.workspace), RUNNER_TEMP=posix(self.temp))
        done = subprocess.run([BASH, "-e", "-o", "pipefail", "-c", script], cwd=self.workspace, env=env, capture_output=True, text=True, timeout=60)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)  # never blocks: this step cannot be what fails the job
        return done, sorted(p.name for p in (self.temp / "metrics-amd64").iterdir())

    def copied_nothing_from_outside(self):
        for p in (self.temp / "metrics-amd64").iterdir():
            self.assertNotIn("SECRET", p.read_text(), p.name)

    def test_reports_of_a_real_output_directory_are_collected(self):
        out = self.workspace / "bench" / "out"
        out.mkdir()
        (out / "bench.json").write_text("{}")
        (out / "coverage-units.txt").write_text(UNITS)
        done, names = self.collect()
        self.assertEqual(names, ["bench.json", "coverage-units.txt", "meta.json"])
        self.assertNotIn("unavailable", done.stdout)

    def test_a_report_that_is_itself_a_link_is_not_copied(self):
        out = self.workspace / "bench" / "out"
        out.mkdir()
        os.symlink(self.outside / "bench.json", out / "bench.json")
        (out / "coverage-units.txt").write_text(UNITS)
        _, names = self.collect()
        self.assertEqual(names, ["coverage-units.txt", "meta.json"])
        self.copied_nothing_from_outside()

    def test_an_output_directory_that_is_a_link_out_of_the_workspace_is_not_read(self):
        # Scenario: the module's code made bench/out a link to a directory outside the workspace
        os.symlink(self.outside, self.workspace / "bench" / "out")
        done, names = self.collect()
        self.assertEqual(names, ["meta.json"])
        self.assertIn("missing or outside the workspace", done.stdout)
        self.copied_nothing_from_outside()

    def test_a_link_in_an_ancestor_of_the_output_directory_is_not_read(self):
        shutil.rmtree(self.workspace / "bench")
        os.symlink(self.outside, self.workspace / "bench")
        (self.outside / "out").mkdir()
        for name in ("bench.json", "coverage-units.txt"):
            (self.outside / "out" / name).write_text("SECRET " + name)
        _, names = self.collect()
        self.assertEqual(names, ["meta.json"])
        self.copied_nothing_from_outside()

    def test_a_link_that_stays_inside_the_workspace_is_read_as_its_canonical_directory(self):
        real = self.workspace / "elsewhere"
        real.mkdir()
        (real / "bench.json").write_text("{}")
        os.symlink(real, self.workspace / "bench" / "out")
        _, names = self.collect()
        self.assertEqual(names, ["bench.json", "meta.json"])

    def test_the_workspace_itself_and_a_missing_directory_are_not_a_report_directory(self):
        (self.workspace / "bench.json").write_text("{}")
        for out in (".", "..", "bench/missing"):
            with self.subTest(out):
                shutil.rmtree(self.temp / "metrics-amd64", ignore_errors=True)
                done, names = self.collect(out)
                self.assertEqual(names, ["meta.json"])
                self.assertIn("unavailable", done.stdout)


class Verify(unittest.TestCase):
    """Criterion 12: only this run's, this commit's, this attempt's artifacts, validated, fail closed."""

    def test_valid_attempt_is_gathered_and_rebuilt_from_validated_numbers(self):
        w = World(self)
        w.add_artifact("amd64")
        w.add_artifact("arm64", files={"coverage-units.txt": UNITS})
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(w.outputs(), {"current": "true", "date": "2026-12-09T01:00:00Z", "status": "success"})
        jobs = json.loads((w.reports() / "jobs.json").read_text())
        # the caller's prefix and the unfinished publisher are dropped
        self.assertEqual([j["name"] for j in jobs], ["kit (linux/amd64)", "kit (linux/arm64)", "one NeoC version"])
        amd64 = w.reports() / "metrics-amd64-1"
        self.assertEqual(sorted(p.name for p in amd64.iterdir()), sorted(good_files()))
        self.assertEqual(json.loads((amd64 / "meta.json").read_text()), {"fingerprint": FINGERPRINT})  # unknown keys dropped
        self.assertEqual(json.loads((amd64 / "bench.json").read_text()), {"operations": {"decode": {"neoc": {"times": [0.00002, 0.00004]}}}})
        self.assertEqual((amd64 / "coverage-units.txt").read_text(), UNITS)
        self.assertEqual(sorted(p.name for p in (w.reports() / "metrics-arm64-1").iterdir()), ["coverage-units.txt"])

    def test_a_failed_validation_run_still_gathers_what_exists(self):
        # Scenario: validation failed on amd64 and collected nothing there; arm64 and the failure are still recorded
        w = World(self)
        w.set_jobs(("one NeoC version", 1), ("kit (linux/amd64)", 1, {"conclusion": "failure", "upload": "skipped"}), ("kit (linux/arm64)", 1),
                   ("publish metrics", 1, {"conclusion": None, "status": "in_progress"}))
        w.add_artifact("arm64")
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("did not upload metrics: amd64 metrics are unavailable", done.stdout)
        self.assertEqual(w.outputs()["status"], "failure")
        self.assertFalse((w.reports() / "metrics-amd64-1").exists())
        self.assertTrue((w.reports() / "metrics-arm64-1").is_dir())
        self.assertEqual({j["name"]: j["conclusion"] for j in json.loads((w.reports() / "jobs.json").read_text())},
                         {"one NeoC version": "success", "kit (linux/amd64)": "failure", "kit (linux/arm64)": "success"})

    def rerun_world(self, rerun_amd64=None, **world):
        """Attempt 1 ran everything and amd64 failed; attempt 2 reruns only amd64 (rerun_amd64 is its job's settings)
        and the publisher. GitHub lists attempt 1's other jobs under attempt 1 only."""
        w = World(self, attempt=2, **world)
        w.set_jobs(("one NeoC version", 1), ("kit (linux/amd64)", 1, {"conclusion": "failure"}), ("kit (linux/arm64)", 1),
                   ("publish metrics", 1, {"conclusion": "success"}))
        if rerun_amd64 is not None:
            w.add_job("kit (linux/amd64)", 2, **rerun_amd64)
        w.add_job("publish metrics", 2, conclusion=None, status="in_progress")
        return w

    def test_a_publisher_only_retry_reuses_the_attempt_that_ran_the_jobs(self):
        # Scenario: attempt 2 reruns only the publisher; every validation job and upload belongs to attempt 1
        w = World(self, attempt=2)
        w.set_jobs(("one NeoC version", 1), ("kit (linux/amd64)", 1), ("kit (linux/arm64)", 1),
                   ("publish metrics", 1, {"conclusion": "failure"}), ("publish metrics", 2, {"conclusion": None, "status": "in_progress"}))
        w.add_artifact("amd64", attempt=1)
        w.add_artifact("arm64", attempt=1, files={"coverage-units.txt": UNITS})
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(w.outputs()["status"], "success")  # the retained jobs passed, whatever attempt 2 reran
        self.assertEqual(sorted(p.name for p in w.reports().iterdir()), ["jobs.json", "metrics-amd64-2", "metrics-arm64-2"])  # normalised
        self.assertEqual(sorted(p.name for p in (w.reports() / "metrics-amd64-2").iterdir()), sorted(good_files()))
        self.assertEqual(sorted(p.name for p in (w.reports() / "metrics-arm64-2").iterdir()), ["coverage-units.txt"])
        self.assertEqual(len(json.loads((w.reports() / "jobs.json").read_text())), 3)

    COPIED = ("one NeoC version", "kit (linux/amd64)", "kit (linux/arm64)", "spec (x86_64-apple-darwin)", "spec (aarch64-apple-darwin)")

    def copied_world(self, attempt, copies_of, rerun=None):
        """Attempt 1 ran every validation job; each later attempt up to `attempt` lists copies of the jobs it did not
        repeat (new ids and run_attempt, the original's timestamps; `copies_of` says which listing each copy is of) and
        really reruns only `rerun`'s jobs (settings per name). Every attempt below the last also ran a publisher."""
        w = World(self, attempt=attempt)
        w.set_jobs(*[(n, 1) for n in self.COPIED], ("publish metrics", 1, {"conclusion": "failure"}))
        for at in range(2, attempt + 1):
            for n in self.COPIED:
                if n in (rerun or {}) and at == attempt:
                    w.add_job(n, at, **rerun[n])
                else:
                    w.add_job(n, at, copy_of=copies_of(at))
            if at < attempt:
                w.add_job("publish metrics", at, conclusion="failure")
        w.add_job("publish metrics", attempt, conclusion=None, status="in_progress")
        return w

    def test_copies_a_publisher_retry_lists_do_not_count_as_this_attempt_s_jobs(self):
        # Scenario (the live SIMD JSON run): `gh run rerun --job <publisher>` made GitHub list the validation jobs again
        # under attempt 2, with new ids and the attempt-1 timestamps; only attempt 1's artifacts exist
        w = self.copied_world(2, lambda at: at - 1)
        w.add_artifact("amd64", attempt=1)
        w.add_artifact("arm64", attempt=1, files={"coverage-units.txt": UNITS})
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertNotIn("No usable", done.stdout)
        self.assertEqual(w.outputs()["status"], "success")
        self.assertEqual(sorted(p.name for p in w.reports().iterdir()), ["jobs.json", "metrics-amd64-2", "metrics-arm64-2"])
        self.assertEqual(sorted(p.name for p in (w.reports() / "metrics-amd64-2").iterdir()), sorted(good_files()))
        self.assertEqual(sorted(p.name for p in (w.reports() / "metrics-arm64-2").iterdir()), ["coverage-units.txt"])
        self.assertEqual({j["name"] for j in json.loads((w.reports() / "jobs.json").read_text())}, set(self.COPIED))

    def test_successive_copies_through_several_attempts_still_point_at_the_executing_attempt(self):
        # Scenario: attempts 2 and 3 are publisher-only retries; attempt 3 lists copies of attempt 2's copies, and a copy
        # taken from attempt 1's listing directly says the same
        for copies_of in (lambda at: at - 1, lambda at: 1):
            w = self.copied_world(3, copies_of)
            w.add_artifact("amd64", attempt=1)
            w.add_artifact("arm64", attempt=1)
            done = w.verify()
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            self.assertNotIn("No usable", done.stdout)
            self.assertEqual(sorted(p.name for p in w.reports().iterdir()), ["jobs.json", "metrics-amd64-3", "metrics-arm64-3"])

    def test_a_partial_rerun_with_a_copied_sibling_takes_the_rerun_and_leaves_a_missing_artifact_unavailable(self):
        # Scenario: attempt 2 really reruns amd64 (and a mac spec) and lists copies of the rest; arm64's report is the
        # attempt-1 one, amd64's attempt-2 artifact never appeared, and attempt 1's amd64 report is not borrowed
        rerun = {"kit (linux/amd64)": {}, "spec (aarch64-apple-darwin)": {}}
        w = self.copied_world(2, lambda at: 1, rerun=rerun)
        w.add_artifact("amd64", attempt=1)
        w.add_artifact("arm64", attempt=1)
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("No usable metrics-amd64-2 of this run (amd64 kit job rerun in this attempt)", done.stdout)
        self.assertNotIn("metrics-arm64-2 of this run", done.stdout)
        self.assertEqual(sorted(p.name for p in w.reports().iterdir()), ["jobs.json", "metrics-arm64-2"])
        # with the rerun's artifact present, amd64 is the rerun's and arm64 still attempt 1's
        w.add_artifact("amd64", attempt=2, files={"coverage-units.txt": UNITS})
        self.assertEqual(w.verify().returncode, 0)
        self.assertEqual((w.reports() / "metrics-amd64-2" / "coverage-units.txt").read_text(), UNITS)
        self.assertEqual(sorted(p.name for p in (w.reports() / "metrics-arm64-2").iterdir()), sorted(good_files()))

    def test_a_copied_failure_stays_the_verdict_and_a_genuine_rerun_of_it_replaces_it(self):
        # Scenario: the x86_64 mac spec failed in attempt 1. Attempt 2 (publisher-only) lists a copy of that failure; attempt 3
        # reruns the spec and it passes. Neither mac target is lost along the way.
        w = World(self, attempt=2)
        w.set_jobs(*[(n, 1) for n in self.COPIED], ("publish metrics", 1, {"conclusion": "failure"}))
        next(j for j in w.job_list if j["name"].endswith("spec (x86_64-apple-darwin)"))["conclusion"] = "failure"
        for n in self.COPIED:
            w.add_job(n, 2, copy_of=1)
        w.add_job("publish metrics", 2, conclusion=None, status="in_progress")
        w.add_artifact("amd64", attempt=1)
        w.add_artifact("arm64", attempt=1)
        self.assertEqual(w.verify().returncode, 0)
        self.assertEqual(w.outputs()["status"], "failure")  # the copy is the same execution: the failure is retained
        statuses = {j["name"]: j["conclusion"] for j in json.loads((w.reports() / "jobs.json").read_text())}
        self.assertEqual(statuses["spec (x86_64-apple-darwin)"], "failure")
        self.assertEqual(statuses["spec (aarch64-apple-darwin)"], "success")
        # attempt 3: the spec really reruns and passes, the others are copies of attempt 2's listing
        w = World(self, attempt=3)
        w.set_jobs(*[(n, 1) for n in self.COPIED], ("publish metrics", 1, {"conclusion": "failure"}))
        next(j for j in w.job_list if j["name"].endswith("spec (x86_64-apple-darwin)"))["conclusion"] = "failure"
        for n in self.COPIED:
            w.add_job(n, 2, copy_of=1)
        w.add_job("publish metrics", 2, conclusion="failure")
        for n in self.COPIED:
            if n == "spec (x86_64-apple-darwin)":
                w.add_job(n, 3)
            else:
                w.add_job(n, 3, copy_of=2)
        w.add_job("publish metrics", 3, conclusion=None, status="in_progress")
        w.add_artifact("amd64", attempt=1)
        w.add_artifact("arm64", attempt=1)
        self.assertEqual(w.verify().returncode, 0)
        self.assertEqual(w.outputs()["status"], "success")

    def test_the_current_publisher_is_found_among_copied_jobs(self):
        # Scenario: attempt 2's listing holds copies of attempt 1's completed publisher; only the running one is this run's
        w = self.copied_world(2, lambda at: 1)
        w.add_job("publish metrics", 2, copy_of=1)
        w.add_artifact("amd64", attempt=1)
        w.add_artifact("arm64", attempt=1)
        self.assertEqual(w.verify().returncode, 0)
        self.assertEqual(w.outputs()["current"], "true")

    def test_a_job_without_execution_timestamps_is_not_trusted_as_an_execution(self):
        # Scenario: a listed job with no start or end cannot be told from a copy, so nothing is gathered from it
        w = World(self)
        for job in w.job_list:
            if job["name"] == "ci / kit (linux/amd64)":
                job["started_at"] = None
        w.write("jobs.json", {"jobs": w.job_list})
        w.add_artifact("amd64")
        w.add_artifact("arm64")
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("No executed kit job for amd64", done.stdout)
        self.assertEqual(w.outputs()["status"], "failure")

    def test_a_failed_subset_rerun_takes_the_rerun_report_and_reuses_the_rest(self):
        # Scenario: amd64 failed in attempt 1 and passed on rerun; arm64 was not rerun
        w = self.rerun_world(rerun_amd64={})
        w.add_artifact("amd64", attempt=1, files={"coverage-units.txt": "unit coverage: 1/9 lines of src/ ran\n"})
        w.add_artifact("amd64", attempt=2)
        w.add_artifact("arm64", attempt=1, files={"coverage-units.txt": UNITS})
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(w.outputs()["status"], "success")  # amd64's newest attempt passed, the others stand
        self.assertEqual(sorted(p.name for p in (w.reports() / "metrics-amd64-2").iterdir()), sorted(good_files()))  # not attempt 1's
        self.assertEqual((w.reports() / "metrics-arm64-2" / "coverage-units.txt").read_text(), UNITS)  # reused, not rerun
        self.assertEqual({j["name"]: j["conclusion"] for j in json.loads((w.reports() / "jobs.json").read_text())},
                         {"one NeoC version": "success", "kit (linux/amd64)": "success", "kit (linux/arm64)": "success"})

    def test_a_rerun_that_lost_its_report_is_unavailable_not_borrowed(self):
        # Scenario: amd64 was rerun and its upload failed; attempt 1's amd64 report belongs to an older execution
        w = self.rerun_world(rerun_amd64={"upload": "failure"})
        w.add_artifact("amd64", attempt=1)
        w.add_artifact("arm64", attempt=1)
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("The amd64 kit job (rerun in this attempt) did not upload metrics", done.stdout)
        self.assertEqual(sorted(p.name for p in w.reports().iterdir()), ["jobs.json", "metrics-arm64-2"])
        # and when the upload step succeeded but its artifact is not there
        w = self.rerun_world(rerun_amd64={})
        w.add_artifact("amd64", attempt=1)
        w.add_artifact("arm64", attempt=1)
        done = w.verify()
        self.assertIn("No usable metrics-amd64-2 of this run (amd64 kit job rerun in this attempt)", done.stdout)
        self.assertEqual(sorted(p.name for p in w.reports().iterdir()), ["jobs.json", "metrics-arm64-2"])

    def test_a_not_rerun_job_whose_report_is_gone_is_unavailable(self):
        w = self.rerun_world(rerun_amd64={})
        w.add_artifact("amd64", attempt=2)
        w.add_artifact("arm64", attempt=1, expired=True)
        done = w.verify()
        self.assertIn("No usable metrics-arm64-1 of this run (arm64 kit job not rerun since attempt 1)", done.stdout)
        self.assertEqual(sorted(p.name for p in w.reports().iterdir()), ["jobs.json", "metrics-amd64-2"])

    def test_a_retained_failure_stays_the_verdict_when_only_other_jobs_rerun(self):
        # Scenario: arm64 failed in attempt 1 and was not rerun; the rerun's own jobs all pass
        w = World(self, attempt=2)
        w.set_jobs(("one NeoC version", 1), ("kit (linux/amd64)", 1, {"conclusion": "failure"}), ("kit (linux/arm64)", 1),
                   ("kit (linux/amd64)", 2), ("publish metrics", 2, {"conclusion": None, "status": "in_progress"}))
        w.job_list[2]["conclusion"] = "failure"  # arm64's retained result
        w.write("jobs.json", {"jobs": w.job_list})
        self.assertEqual(w.verify().returncode, 0)
        self.assertEqual(w.outputs()["status"], "failure")

    def test_another_caller_job_is_not_this_run_s_validation(self):
        # Scenario: a pull-request caller job (skipped on main) and a second caller sharing the workflow
        w = World(self)
        w.set_jobs(("one NeoC version", 1), ("kit (linux/amd64)", 1), ("kit (linux/arm64)", 1),
                   ("one NeoC version", 1, {"caller": "pr", "conclusion": "skipped"}),
                   ("kit (linux/amd64)", 1, {"caller": "other", "conclusion": "failure"}),
                   ("kit (linux/arm64)", 1, {"caller": "", "conclusion": "failure"}),
                   ("publish metrics", 1, {"conclusion": None, "status": "in_progress"}))
        w.write("jobs.json", {"jobs": w.job_list + [{"name": "pr-validation", "run_attempt": 1, "status": "completed", "conclusion": "skipped"}]})
        w.add_artifact("amd64")
        w.add_artifact("arm64")
        self.assertEqual(w.verify().returncode, 0)
        self.assertEqual(w.outputs()["status"], "success")
        self.assertEqual(len(json.loads((w.reports() / "jobs.json").read_text())), 3)

    def test_a_publisher_that_cannot_be_told_from_another_caller_job_publishes_nothing(self):
        w = World(self)
        w.add_job("publish metrics", 1, conclusion=None, status="in_progress", caller="other")
        self.assertNotEqual(w.verify().returncode, 0)
        self.assertNotIn("current", w.outputs())

    def stale(self, w, document, early, reads):
        """The first `reads` reads of `document` (run.json or jobs.json) show `early`, as a lagging endpoint would."""
        w.write(f"stale-{document}", early)
        (w.fixtures / f"stale-{document}.count").write_text(str(reads))

    def test_a_publisher_row_or_attempt_that_is_not_visible_yet_is_read_again_without_loosening_anything(self):
        # Scenario: the jobs list (or the run) lags the job that is already running this publisher
        jobs = lambda w: [j for j in w.job_list if j["name"] != "ci / publish metrics"]
        w = World(self)
        self.stale(w, "jobs.json", {"jobs": jobs(w)}, 2)
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(w.outputs()["current"], "true")
        self.assertEqual(done.stdout.count("reading it again in"), 2)
        calls = (w.tmp / "gh-calls.log").read_text().splitlines()
        endpoint = lambda c: c.split("|", 1)[0]
        run_reads = [c for c in calls if endpoint(c) == f"repos/{REPO}/actions/runs/{w.run_id}"]
        job_reads = [c for c in calls if endpoint(c) == f"repos/{REPO}/actions/runs/{w.run_id}/jobs"]
        self.assertEqual((len(run_reads), len(job_reads)), (3, 3), calls)  # the run is read again with the jobs
        for read in run_reads + job_reads:  # every run and jobs read is fresh
            self.assertEqual(read.split("|", 1)[1:], ["Cache-Control: no-cache"], calls)
        # the attempt itself becoming visible late (the run still reports the previous attempt)
        w = World(self, attempt=2)
        self.stale(w, "run.json", w.run_json(run_attempt=1), 1)
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(w.outputs()["current"], "true")
        self.assertIn("the run does not know this attempt yet", done.stdout)
        # a publisher that never becomes visible fails with the original diagnostic after a bounded number of reads
        w = World(self)
        self.stale(w, "jobs.json", {"jobs": jobs(w)}, 99)
        done = w.verify()
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("cannot tell which caller job runs this publisher; nothing is published", done.stdout)
        self.assertNotIn("current", w.outputs())
        self.assertEqual(done.stdout.count("reading it again in"), 5)
        # more than one candidate is never retried
        w = World(self)
        w.add_job("publish metrics", 1, conclusion=None, status="in_progress", caller="other")
        self.assertNotEqual(w.verify().returncode, 0)
        self.assertEqual(len([c for c in (w.tmp / "gh-calls.log").read_text().splitlines() if "/jobs" in c]), 1)

    def test_foreign_expired_or_ambiguous_artifacts_are_refused(self):
        w = World(self)
        w.add_artifact("amd64", run_id=999)  # another run's artifact under this name
        w.add_artifact("arm64", sha="c" * 40)  # another commit's
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(sorted(p.name for p in w.reports().iterdir()), ["jobs.json"])
        w = World(self)
        w.add_artifact("amd64", expired=True)
        w.add_artifact("arm64")
        w.add_artifact("arm64")  # two of the same name: ambiguous
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(sorted(p.name for p in w.reports().iterdir()), ["jobs.json"])

    def test_invalid_payloads_fail_closed_to_unavailable_never_partial(self):
        # Scenario: anything unexpected in an architecture's artifact makes the whole architecture unavailable
        bad = {
            "extra file": good_files(**{"payload.sh": "echo"}),
            "nested path": {"../bench.json": "{}", "meta.json": "{}"},
            "bench not json": good_files(**{"bench.json": "not json"}),
            "bench NaN": good_files(**{"bench.json": '{"operations":{"d":{"neoc":{"times":[NaN]}}}}'}),
            "bench negative": good_files(**{"bench.json": '{"operations":{"d":{"neoc":{"times":[-1]}}}}'}),
            "bench times text": good_files(**{"bench.json": '{"operations":{"d":{"neoc":{"times":["1"]}}}}'}),
            "bench too many": good_files(**{"bench.json": json.dumps({"operations": {str(i): {} for i in range(201)}})}),
            "bench odd name": good_files(**{"bench.json": '{"operations":{"d\\u0000":{"neoc":{"times":[1]}}}}'}),
            "coverage more than total": good_files(**{"coverage-units.txt": "unit coverage: 9/7 lines of src/ ran\n"}),
            "coverage not a report": good_files(**{"coverage-units.txt": "all good\n"}),
            "fingerprint not a digest": good_files(**{"meta.json": '{"fingerprint":"../../etc"}'}),
            "not ascii": good_files(**{"coverage-units.txt": "unit coverage: 7/9 lines of src/ ran é\n"}),
            "too large": good_files(**{"coverage-units.txt": "unit coverage: 7/9 lines of src/ ran " + "x" * (1 << 20)}),
        }
        for label, files in bad.items():
            with self.subTest(label):
                w = World(self)
                w.add_artifact("amd64", files=files)
                w.add_artifact("arm64")
                done = w.verify()
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
                self.assertIn("amd64 metrics are unavailable", done.stdout)
                self.assertFalse((w.reports() / "metrics-amd64-1").exists())
                self.assertTrue((w.reports() / "metrics-arm64-1").is_dir())  # the other architecture is unaffected
                self.assertFalse((w.tmp / "payload.sh").exists())

    def test_a_corrupt_oversized_or_undownloadable_archive_is_unavailable(self):
        w = World(self)
        w.add_artifact("amd64", archive=b"PK not a zip")
        w.add_artifact("arm64", size=(4 << 20) + 1)
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(sorted(p.name for p in w.reports().iterdir()), ["jobs.json"])
        w = World(self)
        w.add_artifact("amd64")
        (w.fixtures / "zip-501").unlink()  # the download fails
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("download failed", done.stdout)

    def test_a_stale_attempt_publishes_nothing(self):
        # Scenario: a newer attempt of the run exists
        w = World(self, attempt=1)
        w.write("run.json", w.run_json(run_attempt=2))
        w.add_artifact("amd64")
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(w.outputs(), {"current": "false"})
        self.assertEqual(list(w.reports().iterdir()), [])

    def test_a_run_that_is_not_this_commit_on_main_publishes_nothing(self):
        for label, change in {"commit": {"head_sha": "d" * 40}, "branch": {"head_branch": "develop"}, "event": {"event": "pull_request"}, "date": {"created_at": "yesterday"}}.items():
            with self.subTest(label):
                w = World(self)
                w.write("run.json", w.run_json(**change))
                done = w.verify()
                self.assertNotEqual(done.returncode, 0)
                self.assertNotIn("current", w.outputs())

    def test_without_actions_read_the_publisher_fails_visibly(self):
        w = World(self)
        (w.fixtures / "forbidden").write_text("")
        done = w.verify()
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("grant actions: read", done.stdout)


class Publish(unittest.TestCase):
    """Criteria 13 and 14: the writer's environment, the non-force retry, and stale runs."""

    def gathered(self, **world):
        w = World(self, **world)
        w.add_artifact("amd64")
        w.add_artifact("arm64")
        done = w.verify()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        return w

    def test_a_run_is_published_to_a_new_metrics_branch(self):
        w = self.gathered()
        done = w.publish()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        for name in ("history.json", "latest.json"):
            self.assertTrue(w.branch_file(name), name)
        # no dashboard is published any more: the renderer's SVGs are discarded, never committed
        self.assertEqual(w.branch_files(), ["history.json", "latest.json"])
        latest = json.loads(w.branch_file("latest.json"))
        self.assertEqual((latest["run_id"], latest["attempt"], latest["status"], latest["runtime"], latest["commit"]), (1001, 1, "success", "0.3.0", SHA))
        self.assertEqual(w.commits(), ["metrics: 1001/1"])

    def test_the_renderer_gets_no_token_and_only_the_run_s_values(self):
        w = self.gathered()
        self.assertEqual(w.publish().returncode, 0)
        names = w.neoc_env()
        self.assertFalse([n for n in names if "TOKEN" in n or n.startswith("RUNNER") or n in ("GITHUB_REPOSITORY", "FIXTURES", "REPORTS", "NEOC")], names)
        for needed in ("METRICS_REPORTS", "METRICS_OUTPUT", "METRICS_RUNTIME", "METRICS_DATE", "METRICS_STATUS", "GITHUB_RUN_ID", "GITHUB_RUN_NUMBER", "GITHUB_RUN_ATTEMPT", "GITHUB_SHA"):
            self.assertIn(needed, names)

    def test_a_runtime_that_is_not_a_neoc_version_is_not_recorded(self):
        w = self.gathered()
        for neoc in ("0.3.0; rm -rf ~", "latest", "../0.3.0", ""):
            with self.subTest(neoc):
                done = w.publish(neoc=neoc)
                self.assertNotEqual(done.returncode, 0)
        self.assertIsNone(w.branch_file("history.json"))
        for neoc, recorded in (("edge", "edge"), ("v0.3.0", "0.3.0"), ("0.4.0-rc.1", "0.4.0-rc.1")):
            with self.subTest(neoc):
                world = self.gathered()
                self.assertEqual(world.publish(neoc=neoc).returncode, 0)
                self.assertEqual(json.loads(world.branch_file("latest.json"))["runtime"], recorded)

    def test_a_failed_validation_is_recorded_as_failure_with_missing_metrics_unavailable(self):
        w = World(self)
        w.set_jobs(("one NeoC version", 1), ("kit (linux/amd64)", 1, {"conclusion": "failure", "upload": "skipped"}),
                   ("kit (linux/arm64)", 1, {"upload": "skipped"}), ("publish metrics", 1, {"conclusion": None, "status": "in_progress"}))
        self.assertEqual(w.verify().returncode, 0)
        self.assertEqual(w.publish().returncode, 0)
        latest = json.loads(w.branch_file("latest.json"))
        self.assertEqual(latest["status"], "failure")
        self.assertEqual(latest["jobs"], {"one NeoC version": "success", "kit (linux/amd64)": "failure", "kit (linux/arm64)": "success"})
        if not REAL:
            self.assertEqual(latest["platforms"], {})
        else:
            self.assertEqual(latest["platforms"]["amd64"]["timings"], {})
            self.assertNotIn("features", latest["platforms"]["amd64"]["coverage"])

    def test_an_overlapping_run_is_retried_without_force(self):
        # Scenario: another run publishes between this run's fetch and push
        w = self.gathered()
        self.assertEqual(w.publish().returncode, 0)  # the branch exists
        w2 = World(self, run_id=1002)
        w2.add_artifact("amd64")
        w2.remote = w.remote
        w2.gitconfig = w.gitconfig
        self.assertEqual(w2.verify().returncode, 0)
        (w2.bin / "race.json").write_text(json.dumps({"remote": posix(w.remote), "run_id": 777}))
        done = w2.publish()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual((w2.bin / "calls").read_text(), "2")  # rendered again on the latest branch
        self.assertEqual({h["run_id"] for h in w.history()}, {1001, 777, 1002})  # nobody's history was lost
        self.assertEqual(w.commits(), ["metrics: 1002/1", "racer", "metrics: 1001/1"])  # a plain fast-forward chain

    def test_a_branch_that_keeps_refusing_is_not_overwritten(self):
        w = self.gathered()
        self.assertEqual(w.publish().returncode, 0)
        before = w.commits()
        hook = w.remote / "hooks" / "pre-receive"
        w.install(hook, "#!/usr/bin/env bash\necho rejected >&2\nexit 1\n")
        w2 = World(self, run_id=1002)
        w2.remote, w2.gitconfig = w.remote, w.gitconfig
        w2.add_artifact("amd64")
        self.assertEqual(w2.verify().returncode, 0)
        done = w2.publish()
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("Metrics publication failed after five attempts", done.stdout)
        self.assertEqual((w2.bin / "calls").read_text(), "5")
        self.assertEqual(w.commits(), before)

    def test_a_publisher_only_retry_publishes_the_retained_results_as_the_new_attempt(self):
        # Scenario: attempt 1 passed but its publisher failed; attempt 2 reruns the publisher alone
        first = World(self, attempt=1)
        first.add_artifact("amd64")
        first.add_artifact("arm64")
        retry = World(self, attempt=2)
        retry.remote, retry.gitconfig = first.remote, first.gitconfig
        retry.set_jobs(("one NeoC version", 1), ("kit (linux/amd64)", 1), ("kit (linux/arm64)", 1),
                       ("publish metrics", 1, {"conclusion": "failure"}), ("publish metrics", 2, {"conclusion": None, "status": "in_progress"}))
        retry.add_artifact("amd64", attempt=1)
        retry.add_artifact("arm64", attempt=1)
        self.assertEqual(retry.verify().returncode, 0)
        done = retry.publish()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        latest = json.loads(retry.branch_file("latest.json"))
        self.assertEqual((latest["run_id"], latest["attempt"], latest["status"]), (1001, 2, "success"))
        if REAL:
            self.assertIn("decode", latest["platforms"]["amd64"]["timings"])
            self.assertEqual(latest["platforms"]["arm64"]["coverage"]["features"]["covered"], 79)
        else:
            self.assertEqual(latest["platforms"]["amd64"], {"coverage": {"features": {"total": 79, "covered": 79}, "units": {"total": 79, "covered": 70}},
                                                            "timings": {"decode": 0.00002}, "fingerprint": FINGERPRINT})

    @unittest.skipUnless(REAL, "set NEOC_BIN and METRICS_RENDERER_DIR to run the real renderer")
    def test_an_older_run_cannot_replace_a_newer_snapshot(self):
        # Scenario: run 1 finishes publishing after run 2 did
        newer = self.gathered(run_id=2002, run_number=12)
        self.assertEqual(newer.publish().returncode, 0)
        older = World(self, run_id=1001, run_number=11)
        older.remote, older.gitconfig = newer.remote, newer.gitconfig
        older.add_artifact("amd64")
        self.assertEqual(older.verify().returncode, 0)
        done = older.publish()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        history = newer.history()
        self.assertEqual([h["run_id"] for h in history], [1001, 2002])
        self.assertEqual(json.loads(newer.branch_file("latest.json"))["run_id"], 2002)
        self.assertIsNone(newer.branch_file("dashboard.light.svg"))

    @unittest.skipUnless(REAL, "set NEOC_BIN and METRICS_RENDERER_DIR to run the real renderer")
    def test_a_rerun_replaces_only_its_own_earlier_attempt(self):
        first = self.gathered(run_id=3003, run_number=13)
        self.assertEqual(first.publish().returncode, 0)
        rerun = World(self, run_id=3003, run_number=13, attempt=2)
        rerun.remote, rerun.gitconfig = first.remote, first.gitconfig
        rerun.add_artifact("amd64")
        self.assertEqual(rerun.verify().returncode, 0)
        self.assertEqual(rerun.publish().returncode, 0)
        history = first.history()
        self.assertEqual([(h["run_id"], h["attempt"]) for h in history], [(3003, 2)])
        self.assertEqual(history[0]["platforms"]["arm64"]["timings"], {})  # attempt 2 had no arm64 metrics: not borrowed from attempt 1


class Snapshot(unittest.TestCase):
    """The run's snapshot artifact and the data-only branch: no SVG, the current attempt's own record, never the verdict."""

    def published(self, **world):
        w = World(self, **world)
        w.add_artifact("amd64")
        w.add_artifact("arm64", files={"coverage-units.txt": UNITS})
        self.assertEqual(w.verify().returncode, 0)
        done = w.publish()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        return w

    def test_the_snapshot_is_this_run_s_record_of_the_published_history(self):
        w = self.published()
        done, snapshot = w.snapshot()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        record = w.history()[0]
        self.assertEqual(list(snapshot), ["run_id", "run_number", "attempt", "commit", "status", "date", "runtime", "jobs", "platforms"])
        self.assertEqual(snapshot, {k: record[k] for k in snapshot})
        self.assertEqual((snapshot["run_id"], snapshot["attempt"], snapshot["commit"], snapshot["status"], snapshot["runtime"]), (1001, 1, SHA, "success", "0.3.0"))
        self.assertEqual(sorted(snapshot["platforms"]), ["amd64", "arm64"])

    def test_the_snapshot_is_this_run_s_even_when_a_newer_run_is_the_latest(self):
        # Scenario: run 1 finishes publishing after run 2 did; the branch's latest.json is run 2's
        newer = self.published(run_id=2002, run_number=12)
        older = World(self, run_id=1001, run_number=11)
        older.remote, older.gitconfig = newer.remote, newer.gitconfig
        older.add_artifact("amd64")
        self.assertEqual(older.verify().returncode, 0)
        self.assertEqual(older.publish().returncode, 0)
        self.assertEqual(json.loads(older.branch_file("latest.json"))["run_id"], 2002)
        done, snapshot = older.snapshot()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual((snapshot["run_id"], snapshot["run_number"]), (1001, 11))

    def test_a_rerun_snapshots_its_own_attempt(self):
        first = self.published(run_id=3003, run_number=13)
        rerun = World(self, run_id=3003, run_number=13, attempt=2)
        rerun.remote, rerun.gitconfig = first.remote, first.gitconfig
        rerun.add_artifact("amd64")
        self.assertEqual(rerun.verify().returncode, 0)
        self.assertEqual(rerun.publish().returncode, 0)
        _, snapshot = rerun.snapshot()
        self.assertEqual((snapshot["run_id"], snapshot["attempt"]), (3003, 2))
        self.assertIn("decode", snapshot["platforms"]["amd64"]["timings"])
        self.assertEqual(snapshot["platforms"].get("arm64", {}).get("timings", {}), {})  # attempt 2 had no arm64 metrics: not borrowed

    def test_dashboards_already_on_the_branch_are_left_alone_and_not_updated(self):
        # Scenario: a branch published by the dashboard version keeps its SVGs untouched; this version adds none
        w = self.published()
        work = w.tmp / "legacy"
        subprocess.run(["git", "clone", "-q", "-b", "metrics", str(w.remote), str(work)], check=True)
        (work / "dashboard.light.svg").write_text("<svg>old</svg>")
        subprocess.run(["git", "-C", str(work), "add", "."], check=True)
        subprocess.run(["git", "-C", str(work), "-c", "user.name=t", "-c", "user.email=t@x", "commit", "-qm", "legacy"], check=True)
        subprocess.run(["git", "-C", str(work), "push", "-q", "origin", "HEAD:refs/heads/metrics"], check=True)
        later = World(self, run_id=1002)
        later.remote, later.gitconfig = w.remote, w.gitconfig
        later.add_artifact("amd64")
        self.assertEqual(later.verify().returncode, 0)
        self.assertEqual(later.publish().returncode, 0)
        self.assertEqual(later.branch_file("dashboard.light.svg"), "<svg>old</svg>")
        self.assertEqual(later.branch_files(), ["dashboard.light.svg", "history.json", "latest.json"])
        self.assertEqual({h["run_id"] for h in later.history()}, {1001, 1002})

    def test_a_missing_or_invalid_history_leaves_no_snapshot_and_a_visible_failure(self):
        w = self.published()
        handoff = w.temp / "metrics-history" / "history.json"
        self.assertTrue(handoff.is_file())
        for label, content in {"not json": "nope", "NaN": '[{"run_id": NaN}]', "not a list": "{}", "no record of this run": "[]",
                               "two records": json.dumps(w.history() * 2),
                               "bad shape": json.dumps([dict(w.history()[0], status="great")]),
                               "bad commit": json.dumps([dict(w.history()[0], commit="A" * 40)])}.items():
            with self.subTest(label):
                shutil.rmtree(w.temp / "native-module-metrics", ignore_errors=True)
                handoff.write_text(content)
                done, snapshot = w.snapshot()
                self.assertNotEqual(done.returncode, 0)
                self.assertIsNone(snapshot)
        handoff.unlink()
        done, snapshot = w.snapshot()
        self.assertNotEqual(done.returncode, 0)
        self.assertIsNone(snapshot)

    def test_unknown_keys_are_dropped_from_the_snapshot(self):
        w = self.published()
        handoff = w.temp / "metrics-history" / "history.json"
        record = dict(w.history()[0], extra="x", platforms={"amd64": {"coverage": {"units": {"total": 9, "covered": 7, "x": 1}}, "timings": {"a": 1.5}, "other": 1}})
        handoff.write_text(json.dumps([record]))
        _, snapshot = w.snapshot()
        self.assertEqual(snapshot["platforms"], {"amd64": {"coverage": {"units": {"total": 9, "covered": 7}}, "timings": {"a": 1.5}}})
        self.assertNotIn("extra", snapshot)

    def test_the_steps_are_wired_to_the_current_attempt_and_cannot_change_the_verdict(self):
        text = workflow_text()
        steps = {s["name"]: s for s in steps_of(job_lines(text, "publish-metrics"))}
        extract, upload = steps["Extract this run's snapshot"], steps["Upload this run's snapshot"]
        for s in (extract, upload):
            self.assertEqual(s["continue-on-error"], "true")
            self.assertEqual(s["if"], "steps.verify.outputs.current == 'true'")
        body = "\n".join(upload["lines"])
        self.assertIn("name: native-module-metrics", body)
        self.assertIn("path: ${{ runner.temp }}/native-module-metrics/native-module-metrics.json", body)
        self.assertIn("overwrite: true", body)
        # a release is never made here, and the branch gets data only
        self.assertNotIn("gh release", text)
        render = step("Render and publish the metrics history")["run"]
        self.assertIn("git -C \"$dest\" add -- history.json latest.json\n", render)

    def test_the_record_shape_is_the_same_in_the_ci_and_the_release_workflow(self):
        def block(path):
            text = path.read_text(encoding="utf-8")
            begin, end = text.index("# --- the snapshot record"), text.index("# --- end of the snapshot record ---")
            return [l.strip() for l in text[begin:end].splitlines() if l.strip()]
        release = ROOT / ".github" / "workflows" / "native-module-release.yml"
        self.assertEqual(block(WORKFLOW), block(release))


if __name__ == "__main__":
    unittest.main(verbosity=2)
