"""Matched cold Lua CLI probes with per-trial correctness checks."""
from __future__ import annotations

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import shutil
from statistics import median
import subprocess
import tempfile
from time import perf_counter_ns

CASES = ("cli-inline", "cli-args", "cli-require", "cli-error")
SIDES = ("neoc", "openresty")


def plan(case, work):
    if case == "cli-inline":
        return ["run", "-e", "print(1 + 2)"], ["-e", "print(1 + 2)"], "3\n"
    if case == "cli-args":
        (work / "args.lua").write_text(
            'local values = _NEOC_ARGS or arg\nprint(values[1] .. ":" .. values[2])\n', encoding="utf-8",
        )
        return ["run", "args.lua", "--", "alpha", "beta"], ["args.lua", "alpha", "beta"], "alpha:beta\n"
    if case == "cli-require":
        (work / "fixture").mkdir()
        (work / "fixture/values").mkdir()
        (work / "fixture/values/one.lua").write_text('return { value = "ready" }\n', encoding="utf-8")
        (work / "require.lua").write_text(
            'package.path = "./fixture/?.lua"\n'
            'local a = require("values.one")\n'
            'local b = require("values.one")\n'
            'assert(a == b and package.loaded["values.one"] == a)\n'
            'print(a.value)\n', encoding="utf-8",
        )
        return ["run", "require.lua"], ["require.lua"], "ready\n"
    if case == "cli-error":
        (work / "failure.lua").write_text('local line = 2\nerror("parity-sentinel")\n', encoding="utf-8")
        return ["run", "failure.lua"], ["failure.lua"], ""
    raise ValueError(f"Unknown CLI case {case}")


def trial(runtime, command, work, env, expected, expected_exit=0, diagnostic=""):
    start = perf_counter_ns()
    try:
        result = subprocess.run(command, cwd=work, env=env, stdin=subprocess.DEVNULL, capture_output=True,
                                text=True, errors="replace", timeout=30)
    except subprocess.TimeoutExpired:
        return {"runtime": runtime, "command": command, "duration_ns": perf_counter_ns() - start,
                "valid": False, "outcome": "timeout"}
    elapsed = perf_counter_ns() - start
    return {
        "runtime": runtime, "command": command, "duration_ns": elapsed, "exit": result.returncode,
        "stdout": result.stdout, "stderr": result.stderr,
        "valid": result.returncode == expected_exit and result.stdout == expected and diagnostic in result.stderr,
    }


def resolve_executable(binary):
    found = shutil.which(binary)
    if not found:
        raise ValueError(f"Executable not found: {binary}")
    return str(Path(found).resolve())


def runtime_versions(neoc, resty):
    return {label: subprocess.check_output(command, stderr=subprocess.STDOUT, text=True, timeout=15)
            for label, command in {"neoc": [neoc, "--version"], "openresty": [resty, "-V"]}.items()}


def record(case, out, rounds, neoc, resty):
    out.mkdir(parents=True, exist_ok=True)
    records = []
    with tempfile.TemporaryDirectory(prefix="neoc-feature-cli-") as directory:
        work = Path(directory)
        home = work / "home"
        home.mkdir()
        env = {key: value for key, value in os.environ.items() if key in {"PATH", "TMPDIR", "SystemRoot"}}
        env.update({"HOME": str(home), "XDG_CONFIG_HOME": str(home), "XDG_DATA_HOME": str(home),
                    "XDG_CACHE_HOME": str(home), "LANG": "C", "LC_ALL": "C"})
        neo_args, resty_args, expected = plan(case, work)
        inputs = {str(path.relative_to(work)): path.read_text(encoding="utf-8")
                  for path in work.rglob("*.lua")}
        expected_exit = 1 if case == "cli-error" else 0
        diagnostic = {"neoc": "", "openresty": ""}
        if case == "cli-error":
            diagnostic = {"neoc": '[string "failure.lua"]:2: parity-sentinel',
                          "openresty": "failure.lua:2: parity-sentinel"}
        checks = [inputs, neo_args, resty_args, expected, expected_exit, diagnostic]
        fixture = sha256(json.dumps(checks, sort_keys=True).encode()).hexdigest()
        command = {"neoc": [neoc, *neo_args], "openresty": [resty, *resty_args]}
        with (out / "trials.jsonl").open("w", encoding="utf-8") as raw:
            for number in range(rounds + 1):
                order = SIDES if number % 2 else SIDES[::-1]
                for runtime in order:
                    record = {"round": number, "preflight": number == 0,
                              **trial(runtime, command[runtime], work, env, expected, expected_exit, diagnostic[runtime])}
                    raw.write(json.dumps(record) + "\n")
                    raw.flush()
                    records.append(record)
                if number == 0 and not all(record["valid"] for record in records):
                    break
    valid = len(records) == 2 * (rounds + 1) and all(record["valid"] for record in records)
    summary = {"fixture": fixture, "valid": valid, "expected_stdout": expected,
               "expected_exit": expected_exit, "required_stderr": diagnostic}
    if valid:
        summary["pairs_ns"] = [
            {row["runtime"]: row["duration_ns"] for row in records if row["round"] == number}
            for number in range(1, rounds + 1)
        ]
        summary["median_ns"] = {runtime: median(pair[runtime] for pair in summary["pairs_ns"]) for runtime in SIDES}
        summary["median_ratio"] = median(pair["neoc"] / pair["openresty"] for pair in summary["pairs_ns"])
    return summary


def compare_cli(args, out):
    if args.pytest_args:
        raise ValueError("CLI comparisons take --neoc-bin and --resty-bin")
    neoc = resolve_executable(args.neoc_bin)
    resty = resolve_executable(args.resty_bin)
    summary = record(args.case, out, args.rounds, neoc, resty)
    summary["versions"] = runtime_versions(neoc, resty)
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    valid = summary["valid"]
    print(f"{args.case}: {'validated paired trials' if valid else 'response validation failed'} ({out})")
    return int(not valid)


def grade(before, after, tolerance, floor_ns):
    for key in ("schema", "environment", "rounds"):
        if before[key] != after[key]:
            return [f"CLI reference requires matching {key}"]
    if before["cases"].keys() != after["cases"].keys():
        return ["CLI reference requires the same case selection"]
    problems = []
    for case, row in after["cases"].items():
        old = before["cases"][case]
        if not row["valid"] or not old["valid"]:
            problems.append(f"{case}: failed response validation")
            continue
        if row["fixture"] != old["fixture"]:
            problems.append(f"{case}: workload changed")
            continue
        if any(len(value["pairs_ns"]) != after["rounds"] for value in (row, old)):
            problems.append(f"{case}: missing paired trials")
            continue
        for runtime in SIDES:
            previous = old["median_ns"][runtime]
            current = row["median_ns"][runtime]
            change = abs(current - previous) if runtime == "openresty" else current - previous
            if change > previous * tolerance + floor_ns:
                problems.append(f"{case}: {runtime} median changed from {previous / 1e6:.3f} ms to {current / 1e6:.3f} ms")
    return problems


def compare_suite(args):
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if any(out.iterdir()):
        raise ValueError(f"Use an empty results directory: {out}")
    neoc = resolve_executable(args.neoc_bin)
    resty = resolve_executable(args.resty_bin)
    versions = runtime_versions(neoc, resty)
    release = Path("/etc/os-release").read_text(encoding="utf-8")
    cpu = Path("/proc/cpuinfo").read_text(encoding="utf-8")
    cpu_model = next((line.split(":", 1)[1].strip() for line in cpu.splitlines()
                      if line.startswith(("model name", "Processor", "CPU part"))), platform.machine())
    environment = {
        "runner": args.runner, "openresty": versions["openresty"], "os": release, "cpu_model": cpu_model,
        "cpuset": sorted(os.sched_getaffinity(0)), "python": platform.python_version(), "arch": platform.machine(),
    }
    report = {
        "schema": 1, "environment": environment, "versions": versions, "rounds": args.rounds,
        "source": args.revision, "openresty_image_id": args.image_id,
        "neoc_binary_sha256": sha256(Path(neoc).read_bytes()).hexdigest(), "cases": {},
    }
    problems = []
    for case in CASES:
        row = record(case, out / case, args.rounds, neoc, resty)
        report["cases"][case] = row
        if row["valid"]:
            print(f"{case}: " + ", ".join(f"{key} {val / 1e6:.3f} ms" for key, val in row["median_ns"].items()), flush=True)
        else:
            problems.append(f"{case}: failed response validation")
    (out / "baseline.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    if args.baseline:
        problems.extend(grade(json.loads(args.baseline.read_text(encoding="utf-8")), report,
                              args.tolerance, args.noise_floor_ms * 1e6))
    (out / "gate.json").write_text(json.dumps({"passed": not problems, "problems": problems}, indent=2) + "\n", encoding="utf-8")
    for problem in problems:
        print(problem, flush=True)
    return int(bool(problems))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--neoc-bin", required=True)
    parser.add_argument("--resty-bin", default="/usr/local/openresty/bin/resty")
    parser.add_argument("--runner", required=True)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--image-id", required=True)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--tolerance", type=float, default=0.15)
    parser.add_argument("--noise-floor-ms", type=float, default=1)
    args = parser.parse_args()
    if args.rounds < 3 or not 0 <= args.tolerance < 1 or not 0 <= args.noise_floor_ms < float("inf"):
        parser.error("Use at least three rounds and finite non-negative tolerances")
    return compare_suite(args)


if __name__ == "__main__":
    raise SystemExit(main())
