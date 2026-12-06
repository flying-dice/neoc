"""Grade the two library gates and identify when a hosted runner needs a same-machine control."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

import cli_cases
import ratio_lanes

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "neoc/benchmarks/openresty"))
import paired


def read(path):
    return json.loads(path.read_text())


def compare(candidate, baseline):
    return {
        "cli": cli_cases.grade(baseline["cli"], candidate["cli"], 0.15, 1_000_000),
        "modules": paired.grade(candidate["modules"], baseline["modules"]),
    }


def source_for_replay(candidate, reference, problems):
    """Only replay unchanged workloads, limits and OpenResty builds with evidence of control drift."""
    current, old = candidate["modules"], reference["modules"]
    cpu = current["runner"]["cpu_model"] != old["runner"]["cpu_model"]
    drift = any("OpenResty control moved" in row for row in problems["modules"])
    if not (cpu or drift) or old["runner"]["profile"] != "github-hosted-ubuntu-24.04-x64":
        return None
    for key in ("control", "rounds", "topology_profile", "schema"):
        if current[key] != old[key]:
            return None
    def workload(report):
        return {section: {name: row["fixture"] for name, row in report.get(section, {}).items()}
                for section in ("cases", "neoc_only")}
    if any(workload(candidate[lane]) != workload(reference[lane]) for lane in ("modules", "cli")):
        return None
    for lane, key in (("modules", "runner"), ("cli", "environment")):
        past = dict(reference[lane][key])
        now = dict(candidate[lane][key])
        past.pop("cpu_model")
        now.pop("cpu_model")
        if now != past:
            return None
    sha = old["source"]
    if not re.fullmatch(r"[0-9a-f]{40}", sha) or sha != reference["cli"]["source"]:
        raise ValueError("a same-runner replay requires the same immutable source in both references")
    return sha


def measured(directory):
    return {"modules": read(directory / "modules.json"), "cli": read(directory / "cli/baseline.json")}


def accepted(directory, lane):
    encoded = (directory / f"{lane}.json").read_bytes()
    report = json.loads(encoded)
    receipt = read(directory / f"{lane}.source.json")
    if receipt["source"] != report["source"] or receipt["snapshot_sha256"] != hashlib.sha256(encoded).hexdigest():
        raise ValueError(f"{lane}: calibration receipt does not match the accepted report")
    return report


def validate_replay(sample, replay, source):
    if not source or any(row["source"] != source for row in replay.values()):
        raise ValueError("replay source does not match required calibration")
    candidate, control = sample["modules"], replay["modules"]
    for key in ("repository", "run_id", "attempt", "openresty_image_id"):
        if not candidate[key] or candidate[key] != control[key]:
            raise ValueError(f"replay must share the candidate's {key}")
    if candidate["topology"] != control["topology"]:
        raise ValueError("replay used different backing services")
    if sample["cli"]["openresty_image_id"] != replay["cli"]["openresty_image_id"]:
        raise ValueError("replay used a different OpenResty CLI image")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("references", type=Path)
    parser.add_argument("--plan", type=Path, help="write the requested replay source to a GitHub step output")
    parser.add_argument("--replay", type=Path, help="receipts from building and timing the accepted source again on this host")
    args = parser.parse_args()
    sample = measured(args.candidate)
    references = {lane: accepted(args.references, lane) for lane in ("modules", "cli")}
    historical = compare(sample, references)
    source = source_for_replay(sample, references, historical)
    if args.plan:
        with args.plan.open("a") as output:
            print(f"source={source or ''}", file=output)
        if source:
            print(f"Hosted CPU or OpenResty control changed. Replaying accepted revision {source} on this runner.")
        return 0
    problems = historical
    if args.replay:
        replay = measured(args.replay)
        validate_replay(sample, replay, source)
        problems = compare(sample, replay)
    elif source:
        raise ValueError("this runner needs its accepted revision replay before grading")
    control_drift = any("OpenResty control moved" in line for line in problems["modules"]) or any(
        "openresty median changed" in line for line in problems["cli"])
    # The criterion, independent of any self-baseline: each paired workload against the OpenResty reference.
    ratios = {"cli": ratio_lanes.grade("cli", ratio_lanes.cli_ratios(sample["cli"]))}
    if not paired.bad_report(sample["modules"]):
        ratios["modules"] = ratio_lanes.grade("modules", ratio_lanes.modules_ratios(sample["modules"]))
    ratio_problems = {lane: ratio_lanes.ratio_gate.problems(found) for lane, found in ratios.items()}
    status = ("control_drift" if control_drift else "regression" if any(problems.values())
              else "ratio" if any(ratio_problems.values()) else "pass")
    problems = {lane: messages + ratio_problems.get(lane, []) for lane, messages in problems.items()}
    result = {"passed": status == "pass", "status": status, "historical_comparison": historical,
              "replayed_source": source, "problems": problems, "ratio": ratios}
    (args.candidate / "gate.json").write_text(json.dumps(result, indent=2) + "\n")
    for lane, messages in problems.items():
        for message in messages:
            print(f"{lane}: {message}")
    return int(not result["passed"])


if __name__ == "__main__":
    raise SystemExit(main())
