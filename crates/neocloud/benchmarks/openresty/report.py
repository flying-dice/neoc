"""Summarize repeat trials and optionally compare NeoCloud against a saved baseline."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
from statistics import median


LATENCY_NOISE_MS = 0.1


def read_samples(path):
    if path.is_file():
        return json.loads(path.read_text())["samples"]
    files = sorted((*path.glob("*-rate-*.json"), *path.glob("*-concurrency-*.json")))
    return [json.loads(name.read_text()) for name in files]


def group(samples, path):
    groups = defaultdict(list)
    for sample in samples:
        if sample["latency"] is None:
            raise SystemExit(f"Incomplete {sample['runtime']} {sample['mode']} trial in {path}")
        signature = tuple(sample[key] for key in ("workload", "duration", "vus", "rate"))
        signature += (sample.get("http_concurrency", 1),)
        if sample["workload"] in ("mixed", "projection"):
            signature += (sample.get("neo_json_mode", "select"), sample.get("openresty_json_mode", "full"))
        groups[sample["runtime"], sample["mode"], signature].append(sample)
    if not groups:
        raise SystemExit(f"No benchmark samples in {path}")
    for (runtime, mode, _), trials in groups.items():
        routes = measured_routes(trials[0])
        if any(measured_routes(trial) != routes for trial in trials):
            raise SystemExit(f"Inconsistent route coverage in {runtime} {mode} trials in {path}")
    return groups


def measured_routes(trial):
    return {case for case, latency in trial["per_case"].items() if latency is not None}


def lines(samples):
    yield "overall", [trial["latency"] for trial in samples]
    for case in samples[0]["per_case"]:
        if samples[0]["per_case"][case] is not None:
            yield case, [trial["per_case"][case] for trial in samples]


def summarize(samples):
    return {case: tuple(median(trend[key] for trend in trends) for key in ("med", "p(95)", "p(99)"))
            for case, trends in lines(samples)}


def delta(current, previous):
    return f"{(current / previous - 1):+.1%}" if previous else "n/a"


def latency_margin(reference, tolerance):
    return max(reference * tolerance, LATENCY_NOISE_MS)


def throughput(trials):
    return median(trial["successful_rps"] for trial in trials)


def provenance(path):
    if path.is_file():
        return json.loads(path.read_text()).get("provenance", [])
    return [line for name in ("provenance.txt", "runner.txt")
            if (path / name).is_file() for line in (path / name).read_text().splitlines()]


def provenance_field(lines, prefix):
    return next((line.removeprefix(prefix).strip() for line in lines if line.startswith(prefix)), "")


def write_verdict(path, current_details, baseline_details, errors, regressions, control_drift, same_runner):
    current_cpu = provenance_field(current_details, "Model name:")
    reference_cpu = provenance_field(baseline_details, "Model name:")
    if current_cpu and reference_cpu and current_cpu != reference_cpu:
        control_drift.append(f"runner CPU model changed from {reference_cpu} to {current_cpu}")
        print(control_drift[-1])
    if same_runner:
        for prefix in ("GitHub Actions run ", "OpenResty image ID ", "cpuset worker="):
            actual = provenance_field(current_details, prefix)
            previous = provenance_field(baseline_details, prefix)
            if not actual or actual != previous:
                errors.append(f"same-runner control mismatch for {prefix.strip()}")
        current_images = {line for line in current_details if "@sha256:" in line}
        baseline_images = {line for line in baseline_details if "@sha256:" in line}
        if not current_images or current_images != baseline_images:
            errors.append("same-runner control mismatch for pinned backing and load images")
    if errors:
        status = "invalid-evidence"
    elif control_drift:
        status = "unresolved-control-drift" if same_runner else "replay-required"
    elif regressions:
        status = "validated-candidate-slowdown" if same_runner else "candidate-slowdown"
    else:
        status = "passed-same-runner" if same_runner else "passed"
    verdict = {
        "status": status, "evidence_errors": errors, "performance_regressions": regressions,
        "control_drift": control_drift,
        "reference_source": (provenance_field(baseline_details, "NeoCloud image source revision ")
                             or provenance_field(baseline_details, "source revision ")),
    }
    path.write_text(json.dumps(verdict, indent=2) + "\n")
    print(f"\nCheck outcome: {status}")
    return status


def compare_relative(mode, signature, current, baseline, args):
    control_key = ("openresty", mode, signature)
    neo_key = ("neocloud", mode, signature)
    control = current[control_key]
    old_control = baseline[control_key]
    candidate = current[neo_key]
    base = baseline[neo_key]
    errors = []
    print(f"\n{mode} {signature[0]} NeoCloud/OpenResty relative to baseline")
    if mode == "concurrency":
        control_rps = throughput(control)
        old_control_rps = throughput(old_control)
        if not control_rps or not old_control_rps:
            return ["concurrency: OpenResty control has no successful throughput"]
        candidate_ratio = throughput(candidate) / control_rps
        base_ratio = throughput(base) / old_control_rps
        print(f"  {delta(candidate_ratio, base_ratio)} throughput ratio")
        if candidate_ratio < base_ratio * (1 - args.tolerance):
            errors.append("concurrency: throughput relative to OpenResty fell below tolerance")
        return errors

    current_latency, baseline_latency = summarize(candidate), summarize(base)
    control_latency, old_control_latency = summarize(control), summarize(old_control)
    for case, (_, p95, p99) in current_latency.items():
        if case not in control_latency or case not in old_control_latency:
            errors.append(f"rate: OpenResty control is missing {case}")
            continue
        _, previous_p95, previous_p99 = baseline_latency[case]
        _, control_p95, control_p99 = control_latency[case]
        _, old_p95, old_p99 = old_control_latency[case]
        if old_p95 and control_p95:
            expected = previous_p95 * control_p95 / old_p95
            print(f"  {case:10} {delta(p95, expected):>8} p95 ratio")
            if p95 > expected + latency_margin(expected, args.tolerance):
                errors.append(f"rate: {case} p95 relative to OpenResty exceeded tolerance")
        if case == "dynamo" and args.dynamo_p99_tolerance is not None and old_p99 and control_p99:
            expected = previous_p99 * control_p99 / old_p99
            print(f"  {case:10} {delta(p99, expected):>8} p99 ratio")
            if p99 > expected + latency_margin(expected, args.dynamo_p99_tolerance):
                errors.append("rate: dynamo p99 relative to OpenResty exceeded tolerance")
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("results", type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--tolerance", type=float, help="Allowed relative change such as 0.15")
    parser.add_argument("--dynamo-p99-tolerance", type=float, help="Allowed relative change for DynamoDB p99")
    parser.add_argument("--snapshot", type=Path, help="Save the samples and provenance as a reusable baseline")
    parser.add_argument("--runner", help="Runner or hosted runner profile to record and require when comparing")
    parser.add_argument("--expected-rounds", type=int, help="Require this many paired trials for each expected mode")
    parser.add_argument("--expected-mode", action="append", choices=("rate", "concurrency"), default=[])
    parser.add_argument("--verdict", type=Path, help="Save a structured hosted check outcome")
    parser.add_argument("--same-runner", action="store_true", help="Require both snapshots to use the same hosted runner and control")
    args = parser.parse_args()
    if args.baseline and (args.tolerance is None or not 0 <= args.tolerance < 1):
        parser.error("--baseline requires --tolerance between 0 and 1")
    if args.dynamo_p99_tolerance is not None and not 0 <= args.dynamo_p99_tolerance < 1:
        parser.error("--dynamo-p99-tolerance must be between 0 and 1")
    if args.same_runner and (not args.baseline or not args.verdict):
        parser.error("--same-runner requires --baseline and --verdict")
    samples = read_samples(args.results)
    current = group(samples, args.results)
    current_details = provenance(args.results)
    if args.snapshot:
        snapshot = {"runner": args.runner, "samples": samples, "provenance": current_details}
        args.snapshot.write_text(json.dumps(snapshot, indent=2) + "\n")
    baseline = {}
    baseline_details = []
    if args.baseline:
        if args.runner and (not args.baseline.is_file()
                            or json.loads(args.baseline.read_text()).get("runner") != args.runner):
            raise SystemExit("Baseline does not match this runner or hosted profile. Run calibration on it first.")
        baseline = group(read_samples(args.baseline), args.baseline)
        baseline_details = provenance(args.baseline)
    errors = [f"{runtime} {mode}: missing trial group with matching workload parameters"
              for runtime, mode, _ in sorted(baseline.keys() - current.keys())]
    regressions = []
    control_drift = []
    if args.expected_rounds is not None:
        expected = {(runtime, mode) for runtime in ("neocloud", "openresty") for mode in args.expected_mode}
        observed = {(runtime, mode) for runtime, mode, _ in current}
        errors.extend(f"{runtime} {mode}: missing trial group" for runtime, mode in sorted(expected - observed))
        for (runtime, mode, _), trials in sorted(current.items()):
            if len(trials) != args.expected_rounds:
                errors.append(f"{runtime} {mode}: expected {args.expected_rounds} trials, found {len(trials)}")
    matching = set()
    for (runtime, mode, signature), trials in sorted(current.items()):
        received = throughput(trials)
        dropped = sum(t["dropped"] for t in trials)
        invalid = sum(t["invalid"] for t in trials)
        print(f"\n{runtime} {mode} {signature[0]} | {len(trials)} trials | {received:.1f} valid rps"
              f" | {invalid} invalid | {dropped} dropped")
        details = summarize(trials)
        for case, (p50, p95, p99) in details.items():
            print(f"  {case:10} {p50:8.3f} p50  {p95:8.3f} p95  {p99:8.3f} p99 ms")
        if invalid or (mode == "rate" and dropped):
            errors.append(f"{runtime} {mode}: invalid responses or dropped arrivals")
        if not args.baseline:
            continue
        base = baseline.get((runtime, mode, signature))
        if base is None:
            errors.append(f"{runtime} {mode}: no baseline with matching workload parameters")
            continue
        if len(trials) != len(base):
            errors.append(f"{runtime} {mode}: expected {len(base)} trials, found {len(trials)}")
        reference = summarize(base)
        if details.keys() != reference.keys():
            missing = sorted(reference.keys() - details.keys())
            extra = sorted(details.keys() - reference.keys())
            errors.append(f"{runtime} {mode}: route coverage differs, missing {missing}, extra {extra}")
        elif len(trials) == len(base):
            matching.add((runtime, mode, signature))
        previous_rps = throughput(base)
        if any(t["invalid"] or (mode == "rate" and t["dropped"]) for t in base):
            errors.append(f"{runtime} {mode}: invalid responses or dropped arrivals in the baseline")
        print(f"  vs baseline {delta(received, previous_rps)} req/s")
        if runtime == "openresty" and mode == "concurrency" and abs(received - previous_rps) > previous_rps * args.tolerance:
            control_drift.append(f"OpenResty throughput drift exceeded tolerance ({delta(received, previous_rps)})")
        for case, (_, p95, p99) in details.items():
            if case not in reference:
                continue
            _, baseline_p95, baseline_p99 = reference[case]
            print(f"  {case:10} {delta(p95, baseline_p95):>8} p95  {delta(p99, baseline_p99):>8} p99")
            if runtime == "openresty" and mode == "rate" and abs(p95 - baseline_p95) > latency_margin(baseline_p95, args.tolerance):
                control_drift.append(f"OpenResty {case} p95 drift exceeded tolerance ({delta(p95, baseline_p95)})")
            if (runtime == "openresty" and mode == "rate" and case == "dynamo" and args.dynamo_p99_tolerance is not None
                    and abs(p99 - baseline_p99) > latency_margin(baseline_p99, args.dynamo_p99_tolerance)):
                control_drift.append(f"OpenResty dynamo p99 drift exceeded tolerance ({delta(p99, baseline_p99)})")
            if runtime == "neocloud" and mode == "rate":
                if p95 > baseline_p95 + latency_margin(baseline_p95, args.tolerance):
                    regressions.append(f"rate: {case} p95 exceeded tolerance")
                if (case == "dynamo" and args.dynamo_p99_tolerance is not None
                        and p99 > baseline_p99 + latency_margin(baseline_p99, args.dynamo_p99_tolerance)):
                    regressions.append("rate: dynamo p99 exceeded tolerance")
        if runtime == "neocloud" and mode == "concurrency" and received < previous_rps * (1 - args.tolerance):
            regressions.append("concurrency: successful throughput fell below tolerance")

    for runtime, mode, signature in sorted(matching):
        if runtime == "neocloud" and ("openresty", mode, signature) in matching:
            regressions.extend(compare_relative(mode, signature, current, baseline, args))

    for change in control_drift:
        print(change)
    verdict = None
    if args.verdict:
        verdict = write_verdict(args.verdict, current_details, baseline_details, errors, regressions,
                                control_drift, args.same_runner)
    if errors or regressions:
        raise SystemExit("\n" + "\n".join(dict.fromkeys(errors + regressions)))
    if verdict in {"replay-required", "unresolved-control-drift"}:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
