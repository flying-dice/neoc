"""Verify GitHub Actions calibration provenance shared by the service benchmarks."""

import hashlib
import io
import json
import re
import subprocess
import zipfile

REPO = "flying-dice/neoc"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def github(path, *options):
    return subprocess.check_output(["gh", "api", *options, f"repos/{REPO}/{path}"])


def calibration_run(run_id, workflow, attempt, expected_source):
    run = json.loads(github(f"actions/runs/{run_id}"))
    if (run["path"] != workflow or run["event"] != "workflow_dispatch" or run["head_branch"] != "main"
            or run["head_repository"]["full_name"] != REPO or run["status"] != "completed"
            or not re.fullmatch(r"[0-9a-f]{40}", run["head_sha"])):
        raise ValueError(f"expected a completed manual main-branch run of {workflow}")
    if expected_source is not None and run["head_sha"] != expected_source:
        raise ValueError("GitHub run measured a different source revision")
    if attempt is None:
        attempt = run["run_attempt"]
    if not 1 <= attempt <= run["run_attempt"]:
        raise ValueError("attempt is outside the recorded GitHub run history")
    jobs = json.loads(github(f"actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100"))["jobs"]
    artifacts = json.loads(github(f"actions/runs/{run_id}/artifacts?per_page=100"))["artifacts"]
    return run, attempt, jobs, artifacts


def measurement_archive(jobs, artifacts, job_name, artifact_name):
    matching_jobs = [job for job in jobs if job["name"] == job_name]
    if len(matching_jobs) != 1 or matching_jobs[0]["conclusion"] != "success":
        raise ValueError(f"missing successful measurement job: {job_name}")
    matching_artifacts = [item for item in artifacts if item["name"] == artifact_name and not item["expired"]]
    if len(matching_artifacts) != 1:
        raise ValueError(f"missing unique, non-expired measurement artifact: {artifact_name}")
    artifact = matching_artifacts[0]
    data = github(f"actions/artifacts/{artifact['id']}/zip")
    if f"sha256:{sha(data)}" != artifact["digest"]:
        raise ValueError(f"GitHub artifact checksum mismatch: {artifact_name}")
    archive = zipfile.ZipFile(io.BytesIO(data))
    if len(archive.namelist()) != len(set(archive.namelist())):
        archive.close()
        raise ValueError(f"duplicate artifact entries: {artifact_name}")
    return matching_jobs[0], artifact, archive


def verify_trial_order(archive, expected):
    timestamps = [archive.getinfo(name).date_time for name in expected]
    if timestamps != sorted(set(timestamps)):
        raise ValueError("raw trial timestamps do not match the alternating trial order")


def source_receipt(run, attempt, job, artifact, encoded, trials):
    return {
        "run": run["html_url"], "attempt": attempt, "job": job["html_url"], "source": run["head_sha"],
        "artifact_id": artifact["id"], "artifact_digest": artifact["digest"],
        "snapshot_sha256": sha(encoded), "raw_trial_sha256": trials,
    }
