"""Grade a hosted neighbor check with the historical and same-runner comparisons."""
import argparse
import hashlib
import json
from pathlib import Path
import re

from regression import compare

HOSTED_PROFILE = "github-hosted-ubuntu-24.04-x64-4cpu"


def control_images(snapshot):
    services = {"openresty", "postgres", "redis"}
    if snapshot["operation"] == "io":
        services.add("io-upstream")
    images = {}
    for line in snapshot["provenance"]:
        match = re.match(r"^([\w-]+) (sha256:[0-9a-f]{64})\b", line)
        if match and match[1] in services:
            images[match[1]] = match[2]
    if images.keys() != services:
        raise ValueError("incomplete control image provenance")
    return images


def decision(current, accepted, replay=None):
    result = {"status": "incompatible", "replay_source": None, "same_runner": None, "problems": []}
    try:
        historical = compare(current, accepted)
    except (ValueError, KeyError, TypeError) as failure:
        return {**result, "status": "invalid_sample", "problems": [str(failure)]}
    result["historical"] = historical
    if historical["configuration"]:
        return {**result, "problems": historical["configuration"]}
    measured = historical
    needs_replay = historical["cpu_model_changed"] or historical["openresty_drift"]
    if needs_replay:
        source = accepted.get("source", "")
        if accepted["runner"]["profile"] != HOSTED_PROFILE or not re.fullmatch(r"[0-9a-f]{40}", source):
            return {**result, "problems": ["replay requires an immutable, accepted hosted revision"]}
        result["replay_source"] = source
        if replay is None:
            return {**result, "status": "replay_required"}
        try:
            if replay["source"] != source:
                raise ValueError("replay source differs from the accepted revision")
            for key in ("run", "attempt", "runner_image"):
                if not current.get(key) or replay.get(key) != current[key]:
                    raise ValueError(f"replay differs from the candidate job in {key}")
            if control_images(replay) != control_images(current):
                raise ValueError("candidate and replay used different control images")
            measured = compare(current, replay)
            if measured["configuration"] or measured["cpu_model_changed"]:
                raise ValueError("replay differs from the candidate workload or runner")
        except (ValueError, KeyError, TypeError) as failure:
            return {**result, "status": "invalid_replay", "problems": [str(failure)]}
        result["same_runner"] = measured
    elif replay is not None:
        return {**result, "status": "invalid_replay", "problems": ["the historical control is comparable"]}
    if measured["openresty_drift"]:
        return {**result, "status": "control_drift", "problems": measured["openresty_drift"]}
    if measured["neocloud_regressions"]:
        return {**result, "status": "regression", "problems": measured["neocloud_regressions"]}
    return {**result, "status": "pass"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("reference", type=Path)
    parser.add_argument("--plan", type=Path)
    parser.add_argument("--replay", type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    if args.plan and args.replay:
        parser.error("plan before collecting the replay")
    raw = args.reference.read_bytes()
    accepted = json.loads(raw)
    receipt = json.loads(args.reference.with_suffix(".source.json").read_text())
    if (receipt["snapshot_sha256"] != hashlib.sha256(raw).hexdigest()
            or receipt["source"] != accepted["source"]
            or accepted["mode"] != "calibrate" or not accepted["gate"]["passed"]):
        raise SystemExit("accepted snapshot differs from its calibration receipt")
    current = json.loads(args.candidate.read_text())
    replay = json.loads(args.replay.read_text()) if args.replay else None
    outcome = decision(current, accepted, replay)
    outcome["accepted_source"] = accepted["source"]
    outcome["accepted_snapshot_sha256"] = receipt["snapshot_sha256"]
    args.out.write_text(json.dumps(outcome, indent=2) + "\n")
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
