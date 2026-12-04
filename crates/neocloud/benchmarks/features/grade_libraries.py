"""Grade the two library gates and identify when a hosted runner needs a same-machine control."""
import argparse
import json
from pathlib import Path
import re
import sys

import cli_cases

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
        return {name: row["fixture"] for name, row in report["cases"].items()}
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("references", type=Path)
    parser.add_argument("--plan", type=Path, help="write the requested replay source to a GitHub step output")
    parser.add_argument("--replay", type=Path, help="receipts from building and timing the accepted source again on this host")
    args = parser.parse_args()
    sample = measured(args.candidate)
    references = {lane: read(args.references / f"{lane}.json") for lane in ("modules", "cli")}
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
        if not source or any(row["source"] != source for row in replay.values()):
            raise ValueError("replay source does not match required calibration")
        problems = compare(sample, replay)
    elif source:
        raise ValueError("this runner needs its accepted revision replay before grading")
    result = {"passed": not any(problems.values()), "historical_comparison": historical,
              "replayed_source": source, "problems": problems}
    (args.candidate / "gate.json").write_text(json.dumps(result, indent=2) + "\n")
    for lane, messages in problems.items():
        for message in messages:
            print(f"{lane}: {message}")
    return int(not result["passed"])


if __name__ == "__main__":
    raise SystemExit(main())
