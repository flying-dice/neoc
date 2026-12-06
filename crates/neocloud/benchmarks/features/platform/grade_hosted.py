"""Grade hosted platform trials, replaying an immutable reference when necessary."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

from measure import grade, valid_report

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ratio_lanes


HOSTED_PROFILE = "github-hosted-ubuntu-24.04-x64"


def compare_platform(current, accepted):
    runner_before, runner_after = (dict(report["environment"]) for report in (accepted, current))
    cpu_before = runner_before.pop("cpu_model", None)
    cpu_after = runner_after.pop("cpu_model", None)
    result = {"configuration": [], "cpu_model_changed": cpu_before != cpu_after,
              "openresty_drift": [], "neocloud_regressions": []}
    for field in ("schema", "rounds", "selection"):
        if current[field] != accepted[field]:
            result["configuration"].append(f"incompatible {field}")
    if runner_before != runner_after:
        result["configuration"].append("incompatible platform fixture or runner configuration")
    if result["configuration"]:
        return result

    # Render historical metric differences while keeping the recorded hosts intact.
    comparable = {**current, "environment": accepted["environment"]}
    for problem in grade(accepted, comparable, 0.15):
        _, separator, component = problem.partition("/")
        side = component.partition("/")[0]
        if separator and side in {"openresty", "neocloud"}:
            field = "openresty_drift" if side == "openresty" else "neocloud_regressions"
            result[field].append(problem)
        else:
            result["configuration"].append(problem)
    return result


def decision(current, accepted, replay=None):
    result = {"status": "incompatible", "replay_source": None, "same_runner": None, "problems": []}
    if not all(valid_report(report) for report in (current, accepted)):
        return {**result, "status": "invalid_sample", "problems": ["incomplete or failed platform samples"]}
    historical = compare_platform(current, accepted)
    result["historical"] = historical
    if historical["configuration"]:
        return {**result, "problems": historical["configuration"]}
    observed = historical
    if historical["cpu_model_changed"] or historical["openresty_drift"]:
        source = accepted["source"]
        if accepted["environment"]["runner"] != HOSTED_PROFILE or not re.fullmatch(r"[0-9a-f]{40}", source):
            return {**result, "problems": ["replay requires an immutable, accepted hosted revision"]}
        result["replay_source"] = source
        if replay is None:
            return {**result, "status": "replay_required"}
        if replay["source"] != source or not valid_report(replay):
            return {**result, "status": "invalid_replay", "problems": ["missing or incorrect accepted revision"]}
        observed = compare_platform(current, replay)
        if observed["configuration"] or observed["cpu_model_changed"]:
            return {**result, "status": "invalid_replay", "problems": ["replay differs from the candidate workload or runner"]}
        result["same_runner"] = observed
    elif replay is not None:
        return {**result, "status": "invalid_replay", "problems": ["the historical control is comparable"]}
    if observed["openresty_drift"]:
        return {**result, "status": "control_drift", "problems": observed["openresty_drift"]}
    if observed["neocloud_regressions"]:
        return {**result, "status": "regression", "problems": observed["neocloud_regressions"]}
    # The criterion, independent of the self-baseline above: each paired workload against the OpenResty reference.
    ratios = ratio_lanes.grade("platform", ratio_lanes.platform_ratios(current))
    result["ratio"] = ratios
    if ratio_lanes.ratio_gate.problems(ratios):
        return {**result, "status": "ratio", "problems": ratio_lanes.ratio_gate.problems(ratios)}
    return {**result, "status": "pass"}


def read(path):
    return json.loads(path.read_text())


def control_images(directory):
    log = (directory / "provenance.txt").read_text()
    images = dict(re.findall(r"^(openresty|postgres) (sha256:[0-9a-f]{64})\b", log, re.MULTILINE))
    if images.keys() != {"openresty", "postgres"}:
        raise ValueError("incomplete platform control image provenance")
    return images


def verify_replay_host(candidate, replay):
    first = (candidate / "runner.txt").read_text()
    second = (replay / "runner.txt").read_text()
    if len(first.splitlines()) != 4 or not all(first.splitlines()) or first != second:
        raise ValueError("candidate and replay must run in the same GitHub job")
    if control_images(candidate) != control_images(replay):
        raise ValueError("candidate and replay used different control images")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("reference", type=Path)
    parser.add_argument("--plan", type=Path)
    parser.add_argument("--replay", type=Path)
    args = parser.parse_args()
    if args.plan and args.replay:
        parser.error("plan before collecting the replay")
    raw = args.reference.read_bytes()
    accepted = json.loads(raw)
    receipt = read(args.reference.with_suffix(".source.json"))
    if (receipt["snapshot_sha256"] != hashlib.sha256(raw).hexdigest()
            or receipt["source"] != accepted["source"]):
        raise SystemExit("accepted platform snapshot differs from its calibration receipt")
    candidate = read(args.candidate / "baseline.json")
    try:
        replay = None
        if args.replay:
            verify_replay_host(args.candidate, args.replay)
            replay = read(args.replay / "baseline.json")
        outcome = decision(candidate, accepted, replay)
    except (OSError, TypeError, KeyError, ValueError) as failure:
        outcome = {"status": "invalid_replay" if args.replay else "invalid_sample",
                   "replay_source": None, "problems": [str(failure)]}
    outcome["accepted_source"] = accepted["source"]
    outcome["accepted_snapshot_sha256"] = receipt["snapshot_sha256"]
    (args.candidate / "comparison.json").write_text(json.dumps(outcome, indent=2) + "\n")
    if args.plan:
        with args.plan.open("a") as output:
            print(f"source={outcome['replay_source'] or ''}", file=output)
        if outcome["status"] == "replay_required":
            print(f"Replaying {outcome['replay_source']} on the candidate runner.")
            return 0
    if outcome["status"] == "control_drift":
        print("Inconclusive: OpenResty drifted on the same runner.")
    for problem in outcome["problems"]:
        print(problem)
    return int(outcome["status"] != "pass")


if __name__ == "__main__":
    raise SystemExit(main())
