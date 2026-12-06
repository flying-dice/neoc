"""Rotated trials across any number of runtime binaries: the diagnostic companion of paired.py.

    python3 investigate.py --runtime NAME=KIND:PATH [--runtime ...] --out FILE [--rounds N] [--case ID ...]

KIND is `neoc` or `lute` (how the binary is invoked). The first runtime is the baseline: each other runtime's ratio
is the median of its per-round ratios to it. Cases are the interpreter probes below plus any workload id from
workloads.json. Every case first runs in `mode=check` on every runtime and must print the same output. Each round
runs every case once on each runtime; the runtime order rotates by round (two runtimes alternate) and the case order
rotates too. paired.py stays the graded neoc-vs-Lute harness; this one answers "is that Lute binary representative".
"""
import argparse
import json
import os
import shutil
import statistics
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import paired  # noqa: E402
import fixtures  # noqa: E402

PROBES = [
    {"id": "loop-numeric", "kind": "warm", "script": "loop_numeric.luau", "iters": 1, "warm": 0},
    {"id": "loop-tables", "kind": "warm", "script": "loop_tables.luau", "iters": 1, "warm": 0},
]


def parse_runtime(text):
    name, _, rest = text.partition("=")
    kind, _, path = rest.partition(":")
    if not name or kind not in ("neoc", "lute") or not path:
        raise argparse.ArgumentTypeError(f"expected NAME=neoc|lute:PATH, got {text!r}")
    if "/" in path:
        # a path with a directory part is the caller's: the trials run from a scratch directory, so fix it here, once
        path = os.path.abspath(path)
    return {"name": name, "kind": kind, "path": path}


def reject_duplicates(runtimes):
    """Outputs and samples are keyed by name: a repeated name would overwrite the first runtime's."""
    names = [r["name"] for r in runtimes]
    repeated = sorted({n for n in names if names.count(n) > 1})
    if repeated:
        raise SystemExit(f"each --runtime needs its own NAME; repeated: {', '.join(repeated)}")


def check(workload, runtimes, cwd, env):
    outputs = {}
    for runtime in runtimes:
        argv = paired.command(runtime["kind"], runtime["path"], workload["script"],
                              paired.script_args(workload, "check"))
        code, out, err, _ = paired.execute(argv, cwd, env)
        if code != 0:
            raise paired.WorkloadError(f"{runtime['name']} exited {code}: {err.decode(errors='replace')[-500:]}")
        outputs[runtime["name"]] = out
    first = runtimes[0]["name"]
    for name, out in outputs.items():
        if not paired.same_output(outputs[first], out, workload.get("compare", "bytes")):
            raise paired.WorkloadError(f"output differs between {first} and {name}")


def stats(values):
    ordered = sorted(values)
    median = statistics.median(ordered)
    quartiles = statistics.quantiles(ordered, n=4) if len(ordered) >= 2 else [median, median, median]
    return {"median_ns": median, "min_ns": ordered[0], "max_ns": ordered[-1],
            "iqr_ns": quartiles[2] - quartiles[0],
            "spread": (ordered[-1] - ordered[0]) / median if median else None}


def main(argv=None):
    parser = argparse.ArgumentParser()
    parser.add_argument("--runtime", action="append", type=parse_runtime, required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--rounds", type=int, default=11)
    parser.add_argument("--case", action="append")
    parser.add_argument("--scratch", default=None)
    args = parser.parse_args(argv)
    reject_duplicates(args.runtime)

    manifest = paired.load_manifest()
    catalogue = {w["id"]: w for w in PROBES + manifest["workloads"] if w["kind"] != "placeholder"}
    cases = [catalogue[c] for c in (args.case or [w["id"] for w in PROBES])]
    runtimes = args.runtime
    env = dict(os.environ, NEOC_ALLOW=manifest["allow"])
    versions = {r["name"]: paired.subprocess.run([r["path"], "--version"], capture_output=True, text=True,
                                                 check=False).stdout.strip() for r in runtimes}

    work = tempfile.mkdtemp(prefix="neoc-lute-investigate-", dir=args.scratch)
    results = {}
    try:
        for name in os.listdir(os.path.join(HERE, "workloads")):
            shutil.copy(os.path.join(HERE, "workloads", name), work)
        digests = fixtures.write(work)
        for case in cases:
            check(case, runtimes, work, env)
            results[case["id"]] = {"samples_ns": {r["name"]: [] for r in runtimes}, "order": []}
        for round_index in range(args.rounds):
            order = paired.rotated(runtimes, round_index)
            for case in paired.rotated(cases, round_index):
                entry = results[case["id"]]
                for runtime in order:
                    entry["samples_ns"][runtime["name"]].append(
                        paired.sample(case, runtime["kind"], runtime["path"], work, env))
                entry["order"].append([r["name"] for r in order])
            print(f"round {round_index + 1}/{args.rounds} done", file=sys.stderr, flush=True)
    finally:
        shutil.rmtree(work, ignore_errors=True)

    base = runtimes[0]["name"]
    for case_id, entry in results.items():
        entry["stats"] = {name: stats(samples) for name, samples in entry["samples_ns"].items()}
        entry["ratio_to_" + base] = {
            name: statistics.median(s / b for s, b in zip(samples, entry["samples_ns"][base]))
            for name, samples in entry["samples_ns"].items() if name != base}

    report = {"provenance": paired.provenance(), "versions": versions,
              "runtimes": {r["name"]: {"kind": r["kind"], "path": r["path"]} for r in runtimes},
              "rounds": args.rounds, "fixtures": digests, "cases": results}
    with open(args.out, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2)
        handle.write("\n")

    names = [r["name"] for r in runtimes]
    print("| case | " + " | ".join(f"{n} median (min-max, spread)" for n in names) + " | "
          + " | ".join(f"{n}/{base}" for n in names[1:]) + " |")
    for case_id, entry in results.items():
        cells = []
        for n in names:
            s = entry["stats"][n]
            cells.append(f"{paired.human(s['median_ns'])} ({paired.human(s['min_ns'])}-{paired.human(s['max_ns'])},"
                         f" {s['spread']:.0%})")
        ratios = [f"{entry['ratio_to_' + base][n]:.2f}" for n in names[1:]]
        print(f"| {case_id} | " + " | ".join(cells) + " | " + " | ".join(ratios) + " |")
    return 0


if __name__ == "__main__":
    sys.exit(main())
