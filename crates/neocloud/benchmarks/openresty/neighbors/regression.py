"""Record and grade the isolated ten-app workload on a fixed hosted profile."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
from statistics import median
import subprocess

from report import APPS, PROFILES, RUNTIMES

HERE = Path(__file__).resolve().parent
PERCENTILES = ("p(95)", "p(99)")
SETTINGS = ("seed", "rate", "seconds", "foreground_vus", "noise_operation", "openresty_topology")


def summarize(snapshot):
    trials = snapshot["trials"]
    groups = {(runtime, profile): [] for runtime in RUNTIMES for profile in PROFILES}
    noise_clients = set()
    for trial in trials:
        runtime, profile = trial["runtime"], trial["profile"]
        if (runtime, profile) not in groups:
            raise ValueError("unexpected runtime or traffic profile")
        if trial["openresty_topology"] != "isolated" or trial["noise_operation"] != snapshot["operation"]:
            raise ValueError("unexpected isolation topology or noise operation")
        if trial["dropped"] or any(trial[key]["errors"] for key in ("foreground", "neighbours", "noise")):
            raise ValueError(f"{runtime} {profile}: drops or invalid responses")
        apps = trial["per_app"]
        if set(apps) != set(APPS) or any(app["errors"] for app in apps.values()):
            raise ValueError(f"{runtime} {profile}: missing apps or drops or invalid responses")
        if trial["foreground"]["total"] != sum(app["total"] for app in apps.values()):
            raise ValueError(f"{runtime} {profile}: inconsistent foreground counts")
        if trial["foreground"]["total"] < trial["rate"] * trial["seconds"] - 1:
            raise ValueError(f"{runtime} {profile}: foreground trace ended early")
        if profile == "noisy":
            noise_clients.add(trial["noise_vus"])
            if not trial["noise_vus"] or trial["noise"]["total"] < 1:
                raise ValueError(f"{runtime} {profile}: no completed noisy work")
        elif trial["noise_vus"] or trial["noise"]["total"]:
            raise ValueError(f"{runtime} {profile}: unexpected noisy work")
        groups[runtime, profile].append(trial)

    signatures = [sorted(tuple(t[key] for key in SETTINGS) for t in trials) for trials in groups.values()]
    expected = signatures[0]
    if (len(expected) < 3 or len(set(expected)) != len(expected) or len(noise_clients) != 1
            or any(signature != expected for signature in signatures)):
        raise ValueError("expected at least three matched and uniquely seeded trials")

    measurements = {}
    for (runtime, profile), batch in groups.items():
        metrics = {"foreground completed": median(t["foreground"]["total"] for t in batch)}
        if profile == "noisy":
            metrics["noisy work completed"] = median(t["noise"]["total"] for t in batch)
        for app in APPS:
            metrics[f"{app} completed"] = median(t["per_app"][app]["total"] for t in batch)
            for percentile in PERCENTILES:
                values = [t["per_app"][app]["latency"][percentile] for t in batch]
                if any(not math.isfinite(value) or value <= 0 for value in values):
                    raise ValueError(f"{runtime} {profile} {app}: invalid foreground latency")
                metrics[f"{app} {percentile}"] = median(values)
        measurements[runtime, profile] = metrics
    return {"traffic": expected, "noise_clients": noise_clients}, measurements


def compare(current, baseline, tolerance=0.15, latency_floor_ms=0.25):
    runners = [{**(snapshot.get("runner") or {})} for snapshot in (current, baseline)]
    current_cpu, baseline_cpu = (runner.pop("cpu_model", None) for runner in runners)
    result = {
        "configuration": [], "cpu_model_changed": current_cpu != baseline_cpu,
        "openresty_drift": [], "neocloud_regressions": [],
    }
    for field in ("schema", "fixtures", "operation"):
        if current.get(field) != baseline.get(field):
            result["configuration"].append(f"incompatible {field}")
    if runners[0] != runners[1] or not runners[0]:
        result["configuration"].append("incompatible runner")
    if result["configuration"]:
        return result
    traffic, measurements = summarize(current)
    baseline_traffic, reference = summarize(baseline)
    if traffic != baseline_traffic:
        result["configuration"].append("incompatible traffic settings")
        return result
    for (runtime, profile), metrics in measurements.items():
        for name, now in metrics.items():
            before = reference[runtime, profile][name]
            latency = name.endswith(PERCENTILES)
            change = now - before if latency else before - now
            allowed = before * tolerance + (latency_floor_ms if latency else 0)
            if (abs(change) if runtime == "openresty" else change) > allowed:
                field = "openresty_drift" if runtime == "openresty" else "neocloud_regressions"
                result[field].append(f"{runtime} {profile} {name} moved from {before:.3f} to {now:.3f}")
    return result


def grade(current, baseline, tolerance=0.15, latency_floor_ms=0.25):
    result = compare(current, baseline, tolerance, latency_floor_ms)
    if result["configuration"]:
        return result["configuration"]
    if result["cpu_model_changed"]:
        return ["incompatible runner CPU model"]
    return result["openresty_drift"] + result["neocloud_regressions"]


def snapshot(path, operation, profile, cpu_model):
    fixture_names = (
        "../compose.yaml", "../Dockerfile.openresty", "compose.yaml", "delay.conf", "gateway.conf",
        "load.js", "neocloud.luau", "nginx.conf", "openresty.lua", "run.sh", "start-neighbors.sh",
    )
    runner = {
        "profile": profile, "arch": platform.machine(), "cpu_model": cpu_model,
        "allocation": ["runtime=0,1;2CPU;2GiB", "load=2;1CPU", "backends=3;1CPU shared"],
        "neocloud_pool_size": int(os.environ.get("BENCH_VM_POOL_SIZE", "2")),
        "neocloud_http_concurrency": int(os.environ.get("BENCH_HTTP_CONCURRENCY", "1")),
    }
    return {
        "schema": 1, "operation": operation, "runner": runner,
        "fixtures": {name: hashlib.sha256((HERE / name).read_bytes()).hexdigest() for name in fixture_names},
        "source": subprocess.check_output(["git", "-C", str(HERE), "rev-parse", "HEAD"], text=True).strip(),
        "mode": os.environ.get("MODE", "local"),
        "run": os.environ.get("GITHUB_RUN_ID"), "attempt": os.environ.get("GITHUB_RUN_ATTEMPT"),
        "runner_image": os.environ.get("ImageVersion"),
        "provenance": (path / "provenance.txt").read_text().splitlines(),
        "trials": [json.loads(file.read_text()) for file in sorted(path.glob("*-*-*.json"))],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("samples", type=Path)
    parser.add_argument("--operation", choices=("cpu", "io"), required=True)
    parser.add_argument("--profile", required=True)
    parser.add_argument("--cpu-model", required=True)
    parser.add_argument("--snapshot", type=Path, required=True)
    parser.add_argument("--baseline", type=Path)
    args = parser.parse_args()
    current = snapshot(args.samples, args.operation, args.profile, args.cpu_model)
    try:
        summarize(current)
        problems = grade(current, json.loads(args.baseline.read_text())) if args.baseline else []
    except (ValueError, KeyError, TypeError) as failure:
        problems = [str(failure)]
    current["gate"] = {"passed": not problems, "problems": problems}
    with args.snapshot.open("x") as result:
        json.dump(current, result, indent=2)
        result.write("\n")
    for problem in problems:
        print(problem)
    return int(bool(problems))


if __name__ == "__main__":
    raise SystemExit(main())
