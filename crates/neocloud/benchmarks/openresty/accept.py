"""Import a verified GitHub-hosted four-app calibration and its source receipt."""

import argparse
import json
import math
from pathlib import Path
import re
import subprocess
import zipfile

from accept_evidence import calibration_run, github, measurement_archive, sha, source_receipt
from report import measured_routes

HERE = Path(__file__).resolve().parent
WORKFLOW = ".github/workflows/performance.yml"
HOSTED_RUNNER = "GitHub-hosted ubuntu-24.04 x86_64 | four Docker CPUs | shared backing CPU"
ROUTES = {"http", "json", "projection", "postgres", "redis", "dynamo"}
RUNTIMES = ("neocloud", "openresty")


def verify_provenance(provenance, runner, run, attempt, required_rocks):
    source = run["head_sha"]
    image_labels = [json.loads(line.split(" ", 1)[1]) for line in provenance
                    if re.match(r"^sha256:[0-9a-f]{64} \{", line)]
    if not any(labels.get("org.opencontainers.image.revision") == source for labels in image_labels):
        raise ValueError("NeoCloud image revision does not match the calibrated source")
    required = {
        f"source revision {source}", "NeoCloud HTTP concurrency per VM=8", "NeoCloud request tracing disabled",
        "cpuset worker=0,1 load=2 postgres=3 redis=3 localstack=3 upstream=3",
        "load CPU quota=1 memory=512 MiB cpuset=2", "OpenResty worker_processes 2;",
        "OpenResty listener multi_accept on;",
    }
    if not required.issubset(provenance) or not any(re.match(r"^docker x86_64 4 vCPUs ", line) for line in provenance):
        raise ValueError("runtime, source or Docker runner profile mismatch")
    for service in (*RUNTIMES, "postgres", "redis", "localstack", "upstream"):
        resources = "NanoCPUs=2000000000 MemoryBytes=2147483648 Cpuset=0,1" if service in RUNTIMES else (
            r"NanoCPUs=1000000000 MemoryBytes=[1-9][0-9]* Cpuset=3"
        )
        if not any(re.fullmatch(f"{service} {resources}", line) for line in provenance):
            raise ValueError(f"unexpected host allocation: {service}")
    run_line = f"GitHub Actions run {run['html_url']} (attempt {attempt})"
    if (run_line not in runner
            or not any(re.fullmatch(r"GitHub-hosted ubuntu-24\.04 image \S+ \S+", line) for line in runner)
            or not any(re.fullmatch(r"Model name:\s+\S.*", line) for line in runner)):
        raise ValueError("GitHub run, attempt or runner model missing from provenance")
    installed_rocks = {(fields[0], fields[1]) for line in provenance
                       if len(fields := line.split("\t")) == 4 and fields[2] == "installed"}
    for rock in required_rocks:
        name, separator, version = rock.partition("=")
        if not separator or (name, version) not in installed_rocks:
            raise ValueError(f"missing required OpenResty rock: {rock}")


def calibration_artifact(archive, run, attempt, required_rocks):
    encoded = archive.read("baseline.json")
    snapshot = json.loads(encoded)
    if snapshot["runner"] != HOSTED_RUNNER:
        raise ValueError("incompatible hosted runner")
    runner = archive.read("runner.txt").decode().splitlines()
    provenance = archive.read("provenance.txt").decode().splitlines()
    if snapshot["provenance"] != provenance + runner or not archive.read("report.txt").strip():
        raise ValueError("baseline provenance or per-app report is incomplete")
    verify_provenance(provenance, runner, run, attempt, required_rocks)
    modes = {"rate": (64, 400), "concurrency": (32, None)}
    expected_trials = {}
    for round_no in range(1, 4):
        order = RUNTIMES if round_no % 2 else RUNTIMES[::-1]
        for mode in modes:
            for runtime in order:
                expected_trials[f"{runtime}-{mode}-{round_no}.json"] = (runtime, mode)
    if {f for f in archive.namelist() if f.endswith(".json")} != {"baseline.json", *expected_trials}:
        raise ValueError("missing or unexpected raw trials")
    trial_order = sorted(expected_trials, key=lambda name: archive.getinfo(name).date_time)
    if trial_order != list(expected_trials) or len({archive.getinfo(name).date_time for name in trial_order}) != len(trial_order):
        raise ValueError("raw trial timestamps do not match the alternating trial order")
    hashes = {}
    samples = []
    for name, (runtime, mode) in sorted(expected_trials.items()):
        raw = archive.read(name)
        trial = json.loads(raw)
        if ((trial["runtime"], trial["mode"], trial["workload"], trial["duration"], trial["http_concurrency"])
                != (runtime, mode, "mixed", 12, 8) or (trial["vus"], trial["rate"]) != modes[mode]
                or trial["invalid"] != 0 or trial["dropped"] != 0
                or not math.isfinite(trial["successful_rps"]) or trial["successful_rps"] <= 0
                or measured_routes(trial) != ROUTES):
            raise ValueError(f"incomplete or invalid trial: {name}")
        if mode == "rate" and (trial["rate"] - trial["successful_rps"]) * trial["duration"] > 1:
            raise ValueError(f"offered load did not complete: {name}")
        for latency in [trial["latency"], *trial["per_case"].values()]:
            quantiles = [latency[key] for key in ("med", "p(95)", "p(99)", "max")]
            if not all(math.isfinite(value) and value > 0 for value in quantiles) or quantiles != sorted(quantiles):
                raise ValueError(f"invalid latency percentiles: {name}")
        hashes[name] = sha(raw)
        samples.append(trial)
    if samples != snapshot["samples"]:
        raise ValueError("baseline samples differ from the raw measurements")
    return encoded, hashes, trial_order


def import_run(run_id, output, attempt=None, expected_source=None, required_rocks=()):
    run, attempt, jobs, artifacts = calibration_run(run_id, WORKFLOW, attempt, expected_source)
    job, artifact, archive = measurement_archive(jobs, artifacts, "Compare runtimes on standard GitHub-hosted Linux",
                                                 f"neoc-performance-hosted-{attempt}")
    with archive:
        log = github(f"actions/jobs/{job['id']}/logs", "--allow-escape-sequences").decode()
        if set(re.findall(r"^\S+\s+MODE: ([-\w]+)\s*$", log, re.M)) != {"hosted-calibrate"}:
            raise ValueError("measurement job did not run in hosted-calibrate mode")
        encoded, hashes, trial_order = calibration_artifact(archive, run, attempt, required_rocks)
    proof = source_receipt(run, attempt, job, artifact, encoded, hashes)
    proof["trial_order"] = trial_order
    output.mkdir(parents=True, exist_ok=True)
    (output / "reference-github-hosted.json").write_bytes(encoded)
    (output / "reference-github-hosted.source.json").write_text(json.dumps(proof, indent=2) + "\n")
    print(f"four-app service {proof['job']} at {proof['source']}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=int)
    parser.add_argument("--attempt", type=int, help="GitHub run attempt (default: latest)")
    parser.add_argument("--source", help="expected full source commit SHA")
    parser.add_argument("--require-rock", action="append", default=[], metavar="NAME=VERSION",
                        help="require a pinned OpenResty rock in measurement provenance")
    parser.add_argument("--output", type=Path, default=HERE)
    args = parser.parse_args()
    try:
        import_run(args.run, args.output, args.attempt, args.source, args.require_rock)
    except (KeyError, OSError, TypeError, ValueError, zipfile.BadZipFile, subprocess.CalledProcessError) as failure:
        parser.exit(1, f"Cannot import calibration: {failure}\n")


if __name__ == "__main__":
    main()
