"""Paired neoc-vs-Lute trials (decision 026): the same Luau script on both runtimes, in the same container.

    python3 paired.py run --neoc PATH --lute PATH --out FILE [--pairs N] [--case ID ...]
    python3 paired.py table FILE

`run` writes the fixtures to a scratch directory, checks that every workload prints the same output on both
runtimes (a difference is a correctness failure and that workload is not timed), then runs `--pairs` rounds. Each
round runs every workload once on each runtime, alternating which runtime goes first and rotating the workload order,
and records the cost per operation. The ratio is neoc / Lute per round; the reported ratio is the median of those
paired ratios, graded by the module kit's gate (ratio_gate.py: pass up to 1.1, warn above, fail above 1.5).
"""
import argparse
import hashlib
import json
import os
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "openresty"))
sys.path.insert(0, HERE)

import fixtures  # noqa: E402
from ratio_gate import MAX_RATIO, WARN_RATIO, verdict  # noqa: E402

RUNTIMES = ("neoc", "lute")
TIMEOUT = 300


class WorkloadError(Exception):
    """A workload that cannot be graded: an error exit, unparsable output, or output differing between runtimes."""


def load_manifest(path=os.path.join(HERE, "workloads.json")):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def command(runtime, binary, script, args):
    """The argv that runs `script` with `args` (`key=value` strings) on one runtime."""
    if runtime == "neoc":
        return [binary, "run", "--no-prompt", script, *args]  # every argument after the script is its own
    return [binary, "run", script, *args]


def script_args(workload, mode):
    if workload["kind"] == "process":
        return []  # startup: the script takes nothing and prints nothing
    args = [f"mode={mode}"]
    if mode == "time" and workload["kind"] == "warm":
        args += [f"iters={workload['iters']}", f"warm={workload['warm']}"]
    else:
        args += ["iters=1", "warm=0"]
    args += [f"{key}={value}" for key, value in sorted(workload.get("args", {}).items())]
    return args


def execute(argv, cwd, env):
    """Run one process; returns (returncode, stdout bytes, stderr bytes, wall nanoseconds)."""
    started = time.perf_counter_ns()
    proc = subprocess.run(argv, cwd=cwd, env=env, capture_output=True, timeout=TIMEOUT, check=False)
    return proc.returncode, proc.stdout, proc.stderr, time.perf_counter_ns() - started


def parse_elapsed(stdout):
    """(elapsed ns, iterations) from the driver's `ELAPSED_NS <n> ITERS <k>` line."""
    for line in stdout.decode(errors="replace").splitlines():
        parts = line.split()
        if len(parts) == 4 and parts[0] == "ELAPSED_NS" and parts[2] == "ITERS":
            return int(parts[1]), int(parts[3])
    raise WorkloadError(f"no ELAPSED_NS line in {stdout[:200]!r}")


def number_literal(text):
    """A JSON number as its spelling, tagged so that it never equals the string of the same digits (`42` is not
    `"42"`); a JSON array parses to a list, so no JSON value equals the tuple."""
    return ("number", text)


def same_output(neoc, lute, compare):
    """Byte-identical output, or for `compare: json` the same JSON value: the same members with the same number
    literals, in any member order. Lute's `@std/json` writes an object's members in `pairs` order, which differs
    between two runs of Lute itself, so the text alone cannot be the check."""
    if compare != "json":
        return neoc == lute
    try:
        literal = {"parse_float": number_literal, "parse_int": number_literal}
        return json.loads(neoc, **literal) == json.loads(lute, **literal)
    except ValueError:
        return False


def check(workload, binaries, cwd, env):
    """Run the workload's check mode on both runtimes; equal output and a clean exit, or WorkloadError."""
    outputs = {}
    for runtime in RUNTIMES:
        argv = command(runtime, binaries[runtime], workload["script"], script_args(workload, "check"))
        code, out, err, _ = execute(argv, cwd, env)
        if code != 0:
            raise WorkloadError(f"{runtime} exited {code}: {err.decode(errors='replace')[-500:]}")
        outputs[runtime] = out
    if not same_output(outputs["neoc"], outputs["lute"], workload.get("compare", "bytes")):
        raise WorkloadError("output differs: neoc sha256 {} ({} bytes), lute sha256 {} ({} bytes)".format(
            hashlib.sha256(outputs["neoc"]).hexdigest(), len(outputs["neoc"]),
            hashlib.sha256(outputs["lute"]).hexdigest(), len(outputs["lute"])))
    return {"sha256": hashlib.sha256(outputs["lute"]).hexdigest(), "bytes": len(outputs["lute"]),
            "compare": workload.get("compare", "bytes"), "byte_identical": outputs["neoc"] == outputs["lute"]}


def sample(workload, runtime, binary, cwd, env):
    """Nanoseconds per operation for one trial of one runtime."""
    argv = command(runtime, binary, workload["script"], script_args(workload, "time"))
    kind = workload["kind"]
    launches = 1 if kind == "warm" else workload["launches"]
    total = 0
    for _ in range(launches):
        code, out, err, wall = execute(argv, cwd, env)
        if code != 0:
            raise WorkloadError(f"{runtime} exited {code}: {err.decode(errors='replace')[-500:]}")
        if kind == "process":
            total += wall
        else:
            elapsed, iters = parse_elapsed(out)
            total += elapsed / iters
    return total / launches


def summarise(samples):
    """Medians and the median paired ratio from {"neoc": [...], "lute": [...]} (equal length, same rounds)."""
    ratios = [n / l for n, l in zip(samples["neoc"], samples["lute"]) if l > 0]
    ratio = statistics.median(ratios) if ratios else None
    return {
        "neoc_median_ns": statistics.median(samples["neoc"]),
        "lute_median_ns": statistics.median(samples["lute"]),
        "pair_ratios": ratios,
        "ratio": ratio,
        "verdict": verdict(ratio),
        "within_15_percent": ratio is not None and 0.85 <= ratio <= 1.15,
    }


def order_for(round_index):
    """Which runtime goes first in a round: alternating, so neither always runs on a warmer machine."""
    return RUNTIMES if round_index % 2 == 0 else tuple(reversed(RUNTIMES))


def rotated(items, round_index):
    shift = round_index % len(items) if items else 0
    return items[shift:] + items[:shift]


def provenance():
    cpu = ""
    try:
        with open("/proc/cpuinfo", encoding="utf-8") as handle:
            for line in handle:
                if line.lower().startswith(("model name", "cpu part", "hardware")):
                    cpu = line.split(":", 1)[1].strip()
                    break
    except OSError:
        pass
    return {
        "evidence": "local",
        "note": "local Docker evidence, not a GitHub reference",
        "profile": os.environ.get("NEOC_LUTE_BENCH_PROFILE", "local-docker"),
        "variant": os.environ.get("NEOC_LUTE_BENCH_VARIANT", ""),
        "neoc_rev": os.environ.get("NEOC_GIT_REV", ""),
        "lute_image": os.environ.get("NEOC_LUTE_BENCH_LUTE_IMAGE", ""),
        "build_image": os.environ.get("NEOC_LUTE_BENCH_RUST_IMAGE", ""),
        "machine": platform.machine(),
        "kernel": platform.release(),
        "cpu": cpu,
        "cpus_available": len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else os.cpu_count(),
        "started": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    }


def select(manifest, cases):
    """The workloads `cases` names (every one when none is named), in the manifest's order. A name the manifest does
    not hold ends the run before anything is measured."""
    ids = [w["id"] for w in manifest["workloads"]]
    unknown = sorted(set(cases or []) - set(ids))
    if unknown:
        raise SystemExit(f"unknown --case {', '.join(unknown)}; the workloads are: {', '.join(ids)}")
    wanted = set(cases or [])
    return [w for w in manifest["workloads"] if not wanted or w["id"] in wanted]


def run(args):
    manifest = load_manifest()
    workloads = select(manifest, args.case)
    binaries = {"neoc": args.neoc, "lute": args.lute}
    env = dict(os.environ, NEOC_ALLOW=manifest["allow"])
    versions = {}
    for runtime in RUNTIMES:
        versions[runtime] = subprocess.run([binaries[runtime], "--version"], capture_output=True, text=True,
                                           check=False).stdout.strip()

    work = tempfile.mkdtemp(prefix="neoc-lute-", dir=args.scratch)
    try:
        for name in os.listdir(os.path.join(HERE, "workloads")):
            shutil.copy(os.path.join(HERE, "workloads", name), work)
        digests = fixtures.write(work)
        results = {}
        timed = []
        for workload in workloads:
            entry = {key: workload[key] for key in ("kind", "story") if key in workload}
            entry.update({key: workload[key] for key in ("iters", "warm", "launches", "args", "reason") if key in workload})
            results[workload["id"]] = entry
            if workload["kind"] == "placeholder":
                entry["verdict"] = "not measured"
                continue
            try:
                entry["output"] = check(workload, binaries, work, env)
            except WorkloadError as error:
                entry["verdict"] = "fail"
                entry["error"] = f"correctness: {error}"
                print(f"correctness failure: {workload['id']}: {error}", file=sys.stderr)
                continue
            entry["samples_ns"] = {runtime: [] for runtime in RUNTIMES}
            entry["order"] = []
            timed.append(workload)

        for round_index in range(args.pairs):
            order = order_for(round_index)
            for workload in rotated(timed, round_index):
                entry = results[workload["id"]]
                if "error" in entry:
                    continue
                try:
                    pair = {runtime: sample(workload, runtime, binaries[runtime], work, env) for runtime in order}
                except WorkloadError as error:
                    entry["verdict"] = "fail"
                    entry["error"] = f"run: {error}"
                    continue
                for runtime in RUNTIMES:
                    entry["samples_ns"][runtime].append(pair[runtime])
                entry["order"].append(list(order))
            print(f"round {round_index + 1}/{args.pairs} done", file=sys.stderr, flush=True)

        for workload in timed:
            entry = results[workload["id"]]
            if "error" not in entry:
                entry.update(summarise(entry["samples_ns"]))
    finally:
        shutil.rmtree(work, ignore_errors=True)

    report = {
        "provenance": provenance(),
        "versions": versions,
        "pairs": args.pairs,
        "gate": {"warn_above": WARN_RATIO, "fail_above": MAX_RATIO},
        "fixtures": digests,
        "workloads": results,
    }
    with open(args.out, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2)
        handle.write("\n")
    print(table(report))
    return 1 if any(entry.get("verdict") == "fail" for entry in results.values()) else 0


def human(ns):
    if ns >= 1e6:
        return f"{ns / 1e6:.2f} ms"
    if ns >= 1e3:
        return f"{ns / 1e3:.1f} µs"
    return f"{ns:.0f} ns"


def table(report):
    lines = ["| Workload | neoc median | Lute median | Ratio (neoc/Lute) | Samples | Verdict |",
             "| --- | ---: | ---: | ---: | ---: | --- |"]
    for name, entry in report["workloads"].items():
        if "ratio" in entry:
            lines.append(f"| {name} | {human(entry['neoc_median_ns'])} | {human(entry['lute_median_ns'])} | "
                         f"{entry['ratio']:.2f} | {len(entry['pair_ratios'])} | {entry['verdict']} |")
        else:
            why = entry.get("error") or entry.get("reason", "")
            lines.append(f"| {name} | | | | | {entry.get('verdict', '')}: {why} |")
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    run_parser = sub.add_parser("run")
    run_parser.add_argument("--neoc", required=True)
    run_parser.add_argument("--lute", required=True)
    run_parser.add_argument("--out", required=True)
    run_parser.add_argument("--pairs", type=int, default=11)
    run_parser.add_argument("--case", action="append")
    run_parser.add_argument("--scratch", default=None, help="where the fixtures are written (a tmpfs in bench.sh)")
    table_parser = sub.add_parser("table")
    table_parser.add_argument("report")
    args = parser.parse_args(argv)
    if args.command == "table":
        with open(args.report, encoding="utf-8") as handle:
            print(table(json.load(handle)))
        return 0
    return run(args)


if __name__ == "__main__":
    sys.exit(main())
