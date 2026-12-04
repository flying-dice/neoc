"""Summarize repeat trials and optionally compare NeoCloud against a saved baseline."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
from statistics import median


def load(path):
    if path.is_file():
        samples = json.loads(path.read_text())["samples"]
    else:
        samples = [json.loads(name.read_text()) for name in sorted(path.glob("*.json"))]
    groups = defaultdict(list)
    for sample in samples:
        if sample["latency"] is None:
            raise SystemExit(f"Incomplete {sample['runtime']} {sample['mode']} trial in {path}")
        signature = tuple(sample[key] for key in ("workload", "duration", "vus", "rate"))
        groups[sample["runtime"], sample["mode"], signature].append(sample)
    if not groups:
        raise SystemExit(f"No benchmark samples in {path}")
    return groups


def lines(samples):
    yield "overall", [trial["latency"] for trial in samples]
    for case in samples[0]["per_case"]:
        if samples[0]["per_case"][case] is not None:
            yield case, [trial["per_case"][case] for trial in samples]


def summarize(samples):
    return {case: tuple(median(trend[key] for trend in trends) for key in ("med", "p(95)", "p(99)"))
            for case, trends in lines(samples)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("results", type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--tolerance", type=float, help="Allowed relative change such as 0.15")
    args = parser.parse_args()
    if args.baseline and (args.tolerance is None or not 0 <= args.tolerance < 1):
        parser.error("--baseline requires --tolerance between 0 and 1")
    current = load(args.results)
    baseline = load(args.baseline) if args.baseline else {}
    regressions = []
    for (runtime, mode, signature), trials in sorted(current.items()):
        received = median(t["successful_rps"] for t in trials)
        dropped = sum(t["dropped"] for t in trials)
        invalid = sum(t["invalid"] for t in trials)
        print(f"\n{runtime} {mode} {signature[0]} | {len(trials)} trials | {received:.1f} valid rps"
              f" | {invalid} invalid | {dropped} dropped")
        details = summarize(trials)
        for case, (p50, p95, p99) in details.items():
            print(f"  {case:10} {p50:8.3f} p50  {p95:8.3f} p95  {p99:8.3f} p99 ms")
        if not args.baseline or runtime != "neocloud":
            continue

        base = baseline.get((runtime, mode, signature))
        if base is None:
            regressions.append(f"{mode}: no baseline with matching workload parameters")
            continue
        if invalid or any(t["invalid"] for t in base):
            regressions.append(f"{mode}: invalid responses in current or baseline")
        if mode == "rate":
            if dropped or any(t["dropped"] for t in base):
                regressions.append("rate: dropped arrivals in current or baseline")
            reference = summarize(base)
            for case, (_, p95, _) in details.items():
                if p95 > reference[case][1] * (1 + args.tolerance):
                    regressions.append(f"rate: {case} p95 exceeded tolerance")
        elif received < median(t["successful_rps"] for t in base) * (1 - args.tolerance):
            regressions.append("concurrency: successful throughput fell below tolerance")

    if regressions:
        raise SystemExit("\n" + "\n".join(regressions))


if __name__ == "__main__":
    main()
