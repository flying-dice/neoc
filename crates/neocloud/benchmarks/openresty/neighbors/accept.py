"""Import a verified GitHub-hosted ten-app calibration and its source receipts."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import zipfile

from grade_hosted import HOSTED_PROFILE, control_images
from regression import summarize
from report import PROFILES, RUNTIMES

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[4]
sys.path.append(str(HERE.parent))
from accept_evidence import calibration_run, measurement_archive, sha, source_receipt, verify_trial_order

WORKFLOW = ".github/workflows/performance-neighbors.yml"
OPERATIONS = ("cpu", "io")
FIXTURES = (
    "../compose.yaml", "../Dockerfile.openresty", "compose.yaml", "delay.conf", "gateway.conf",
    "load.js", "neocloud.luau", "nginx.conf", "openresty.lua", "run.sh", "start-neighbors.sh",
)


def revision_fixtures(revision):
    return {
        name: sha(subprocess.check_output([
            "git", "-C", str(ROOT), "show", f"{revision}:{(HERE / name).resolve().relative_to(ROOT)}",
        ]))
        for name in FIXTURES
    }


def calibration_artifact(archive, operation, run, attempt, fixtures):
    files = archive.namelist()
    encoded = archive.read("baseline.json")
    checksum = sha(encoded)
    if archive.read("baseline.sha256").decode().split() != [checksum, "baseline.json"]:
        raise ValueError("baseline checksum mismatch")
    snapshot = json.loads(encoded)
    if (snapshot["schema"] != 1 or snapshot["operation"] != operation or snapshot["mode"] != "calibrate"
            or snapshot["source"] != run["head_sha"] or snapshot["run"] != str(run["id"])
            or snapshot["attempt"] != str(attempt) or snapshot["gate"] != {"passed": True, "problems": []}):
        raise ValueError("baseline does not record a successful calibration from this run and attempt")
    if snapshot["fixtures"] != fixtures:
        raise ValueError("fixture checksums do not match the calibrated source revision")
    runner = snapshot["runner"]
    if (runner["profile"] != HOSTED_PROFILE or runner["arch"] != "x86_64" or not runner["cpu_model"]
            or runner["allocation"] != ["runtime=0,1;2CPU;2GiB", "load=2;1CPU", "backends=3;1CPU shared"]
            or runner["neocloud_pool_size"] != 2 or runner["neocloud_http_concurrency"] != 8
            or not snapshot["runner_image"]):
        raise ValueError("incompatible hosted runner")
    provenance = archive.read("trials/provenance.txt").decode().splitlines()
    required_provenance = {
        f"{run['html_url']} attempt {attempt} (calibrate)", f"source revision {run['head_sha']}",
        "NeoCloud HTTP concurrency per VM=8", "NeoCloud VMs per app=2, 2 Tokio threads",
        "OpenResty topology=isolated", "load CPU quota=1 cpuset=2",
    }
    if (provenance != snapshot["provenance"] or not required_provenance.issubset(provenance)
            or not any(re.match(r"^docker x86_64 4 vCPUs ", line) for line in provenance)):
        raise ValueError("runner or source provenance mismatch")
    services = {"neocloud", *control_images(snapshot)}
    for service in services:
        resources = "NanoCPUs=2000000000 MemoryBytes=2147483648 Cpuset=0,1" if service in RUNTIMES else (
            r"NanoCPUs=1000000000 MemoryBytes=[1-9][0-9]* Cpuset=3"
        )
        if not any(re.fullmatch(rf"{service} sha256:[0-9a-f]{{64}} {resources}", line) for line in provenance):
            raise ValueError(f"unexpected host allocation: {service}")
    if not archive.read("trials/report.md").strip():
        raise ValueError("missing per-app report")
    trial_names = {
        f"trials/{runtime}-{profile}-{round_no}.json": (runtime, profile, round_no)
        for runtime in RUNTIMES for profile in PROFILES for round_no in range(1, 4)
    }
    if {file for file in files if file.startswith("trials/") and file.endswith(".json")} != trial_names.keys():
        raise ValueError("missing or unexpected raw trials")
    odd_round = (("neocloud", "clean"), ("openresty", "clean"), ("openresty", "noisy"), ("neocloud", "noisy"))
    even_round = odd_round[2:] + odd_round[:2]
    verify_trial_order(archive, [f"trials/{runtime}-{profile}-{round_no}.json"
                                 for round_no, order in enumerate((odd_round, even_round, odd_round), start=1)
                                 for runtime, profile in order])
    trial_hashes = {}
    trials = []
    for name, (runtime, profile, round_no) in sorted(trial_names.items()):
        raw = archive.read(name)
        trial = json.loads(raw)
        if ((trial["runtime"], trial["profile"], trial["seed"]) != (runtime, profile, 47000 + round_no)
                or (trial["rate"], trial["seconds"], trial["foreground_vus"], trial["noise_vus"])
                != (600, 8, 256, 8 if profile == "noisy" else 0)):
            raise ValueError(f"unexpected trial settings: {name}")
        trials.append(trial)
        trial_hashes[name] = sha(raw)
    if snapshot["trials"] != trials:
        raise ValueError("baseline trials differ from the raw measurements")
    summarize(snapshot)
    return encoded, trial_hashes


def import_run(run_id, operations, output, attempt=None, expected_source=None):
    run, attempt, jobs, artifacts = calibration_run(run_id, WORKFLOW, attempt, expected_source)
    fixtures = revision_fixtures(run["head_sha"])
    verified = {}
    for operation in operations:
        job, artifact, archive = measurement_archive(
            jobs, artifacts, f"Measure {operation} interference", f"neocloud-neighbors-{operation}-{attempt}",
        )
        with archive:
            encoded, trials = calibration_artifact(archive, operation, run, attempt, fixtures)
        verified[operation] = (encoded, source_receipt(run, attempt, job, artifact, encoded, trials))

    output.mkdir(parents=True, exist_ok=True)
    for operation, (encoded, proof) in verified.items():
        name = f"reference-github-hosted-{operation}"
        (output / f"{name}.json").write_bytes(encoded)
        (output / f"{name}.source.json").write_text(json.dumps(proof, indent=2) + "\n")
        print(f"{operation} {proof['job']} at {proof['source']}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=int)
    parser.add_argument("--profile", choices=("all", *OPERATIONS), default="all")
    parser.add_argument("--attempt", type=int, help="GitHub run attempt (default: latest)")
    parser.add_argument("--source", help="expected full source commit SHA")
    parser.add_argument("--output", type=Path, default=HERE)
    args = parser.parse_args()
    operations = OPERATIONS if args.profile == "all" else (args.profile,)
    try:
        import_run(args.run, operations, args.output, args.attempt, args.source)
    except (KeyError, OSError, TypeError, ValueError, zipfile.BadZipFile, subprocess.CalledProcessError) as failure:
        parser.exit(1, f"Cannot import calibration: {failure}\n")


if __name__ == "__main__":
    main()
