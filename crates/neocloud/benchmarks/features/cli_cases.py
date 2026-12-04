"""Matched cold Lua CLI probes with per-trial correctness checks."""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
from statistics import median
import subprocess
import tempfile
from time import perf_counter_ns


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
    raise ValueError(f"Unknown CLI case {case}")


def trial(runtime, command, work, env, expected):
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
        "valid": result.returncode == 0 and result.stdout == expected,
    }


def resolve_executable(binary):
    found = shutil.which(binary)
    if not found:
        raise ValueError(f"Executable not found: {binary}")
    return str(Path(found).resolve())


def compare_cli(args, out):
    if args.pytest_args:
        raise ValueError("CLI comparisons take --neoc-bin and --resty-bin")
    neoc = resolve_executable(args.neoc_bin)
    resty = resolve_executable(args.resty_bin)
    versions = {
        label: subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=15).stdout
        for label, command in {"neoc": [neoc, "--version"], "openresty": [resty, "-V"]}.items()
    }
    records = []
    with tempfile.TemporaryDirectory(prefix="neoc-feature-cli-") as directory:
        work = Path(directory)
        home = work / "home"
        home.mkdir()
        env = {key: value for key, value in os.environ.items() if key in {"PATH", "TMPDIR", "SystemRoot"}}
        env.update({"HOME": str(home), "XDG_CONFIG_HOME": str(home), "XDG_DATA_HOME": str(home),
                    "XDG_CACHE_HOME": str(home), "LANG": "C", "LC_ALL": "C"})
        neo_args, resty_args, expected = plan(args.case, work)
        command = {"neoc": [neoc, *neo_args], "openresty": [resty, *resty_args]}
        order = list(command)
        with (out / "trials.jsonl").open("w", encoding="utf-8") as raw:
            for number in range(args.rounds + 1):
                for runtime in order:
                    record = {"round": number, "preflight": number == 0,
                              **trial(runtime, command[runtime], work, env, expected)}
                    raw.write(json.dumps(record) + "\n")
                    raw.flush()
                    records.append(record)
                order.reverse()
                if number == 0 and not all(record["valid"] for record in records):
                    break
    valid = len(records) == 2 * (args.rounds + 1) and all(record["valid"] for record in records)
    summary = {"valid": valid, "versions": versions, "expected_stdout": expected}
    if valid:
        summary["median_ns"] = {
            runtime: median(row["duration_ns"] for row in records if row["runtime"] == runtime and not row["preflight"])
            for runtime in command
        }
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    print(f"{args.case}: {'validated paired trials' if valid else 'response validation failed'} ({out})")
    return int(not valid)
