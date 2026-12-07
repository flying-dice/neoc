"""Paired working-tree measurement: the module runner's driver and command line, both binaries alternating, 7 pairs.

The runner's own `compare` needs a committed candidate; this records the candidate as an uncommitted working tree
instead, with both binaries' SHA-256, and makes no keep/review decision of its own beyond printing the numbers.
"""
import argparse, hashlib, importlib.util, json, statistics, sys, tempfile
from pathlib import Path
HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("runner", HERE.parents[1] / "run.py")
runner = importlib.util.module_from_spec(spec); spec.loader.exec_module(runner)
a = argparse.ArgumentParser()
a.add_argument("--module", required=True); a.add_argument("--grant", action="append", default=[])
a.add_argument("--baseline", type=Path, required=True); a.add_argument("--candidate", type=Path, required=True)
a.add_argument("--cases", choices=["runner", "harness"], default="runner")
a.add_argument("--sample-ms", type=int, default=100); a.add_argument("--out", type=Path, required=True)
args = a.parse_args()
args.baseline, args.candidate, args.out = (p.resolve() for p in (args.baseline, args.candidate, args.out))
if args.cases == "harness":
    # fixtures/: the OpenResty pairing's compile fixture with a guard added; the runner reads cases/ and measure.luau
    # under its HERE, so they are put side by side in a scratch folder
    staging = Path(tempfile.mkdtemp())
    (staging / "cases").mkdir()
    for case in (HERE / "fixtures").glob("*.luau"):
        (staging / "cases" / case.name).write_text(case.read_text())
    (staging / "measure.luau").write_text((runner.HERE / "measure.luau").read_text())
    runner.HERE = staging
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
bins = {"baseline": args.baseline / "neoc", "candidate": args.candidate / "neoc"}
report = dict(note="working-tree paired measurement, not the runner's archived compare",
              binaries={k: dict(path=str(v), sha256=sha(v)) for k, v in bins.items()}, host=runner.host_info(), cases={})
with tempfile.TemporaryDirectory() as tmp:
    driver = runner.write_driver(Path(tmp), args.module)
    names = runner.trial(bins["baseline"], driver, args.module, 0, 0, args.grant).splitlines()
    for index, name in enumerate(names, 1):
        sample = lambda side, n: int(runner.trial(bins[side], driver, args.module, index, n, args.grant))
        count = runner.calibrate(lambda n: sample("baseline", n), runner.MAX_ITERATIONS, args.sample_ms * 1_000_000)
        pairs = []
        for n in range(runner.ROUNDS):
            order = ["baseline", "candidate"] if n % 2 == 0 else ["candidate", "baseline"]
            pairs.append({side: sample(side, count) for side in order})
        gains = [runner.gain_pct(p) for p in pairs]
        report["cases"][name] = dict(iterations=count, pairs_ns=pairs, gain_pct=statistics.median(gains),
                                     faster_pairs=sum(g > 0 for g in gains),
                                     baseline_ns_per_op=statistics.median(p["baseline"] for p in pairs) / count,
                                     candidate_ns_per_op=statistics.median(p["candidate"] for p in pairs) / count)
        c = report["cases"][name]
        print(name, f"base {c['baseline_ns_per_op']:.0f} ns/op, cand {c['candidate_ns_per_op']:.0f} ns/op, "
              f"median gain {c['gain_pct']:.2f}%, faster {c['faster_pairs']}/7", flush=True)
args.out.write_text(json.dumps(report, indent=2) + "\n")
