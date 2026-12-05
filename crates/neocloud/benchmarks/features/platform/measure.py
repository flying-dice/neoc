"""Measure equivalent operations from one client on the two isolated worker services."""
import argparse
import hashlib
import http.client
import json
import os
from pathlib import Path
import platform
from statistics import median
import subprocess
import time
import uuid

SIDES = ("neocloud", "openresty")
CASES = ("env", "node", "kv", "queue", "cron")
PATH = "/apps/feature-platform"
METRICS = {
    "env": {"response_ns"},
    "node": {"response_ns"},
    "kv": {"put_ns", "get_ns"},
    "queue": {"enqueue_ns", "delivery_observed_ns"},
    "cron": {"dispatch_and_commit_ns"},
}
SAMPLES_PER_TRIAL = {"env": 11, "node": 11, "kv": 7, "queue": 3, "cron": 1}
# Queue observation includes a half-second poll phase. Cron dispatch is aligned
# on a whole UTC second in NeoCloud and on a millisecond timer in OpenResty.
FLOOR_NS = {"delivery_observed_ns": 250_000_000, "dispatch_and_commit_ns": 300_000_000}


class Client:
    def __init__(self, side):
        self.http = http.client.HTTPConnection(side, 8080, timeout=3)

    def fetch(self, path, method="GET", body=None):
        started = time.perf_counter_ns()
        self.http.request(method, PATH + path, body)
        reply = self.http.getresponse()
        text = reply.read().decode()
        return reply.status, text, time.perf_counter_ns() - started


def require(reply, expected):
    assert reply[:2] == expected, f"Expected {expected!r}, got {reply[:2]!r}"
    return reply[2]


def wait_for(client, path, timeout):
    began = time.perf_counter_ns()
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        status, text, _ = client.fetch(path)
        if status == 200:
            return text, time.perf_counter_ns() - began
        assert (status, text) == (404, "pending"), (path, status, text)
        time.sleep(0.025)
    raise ValueError(f"No result for {path} within {timeout} seconds")


def sample(client, case, token):
    if case in ("env", "node"):
        expected = {"env": "feature-value", "node": "feature-node"}[case]
        return {"response_ns": require(client.fetch("/" + case), (200, expected))}
    if case == "kv":
        path = "/kv/" + token
        value = "durable:" + token
        return {
            "put_ns": require(client.fetch(path, "PUT", value), (200, value)),
            "get_ns": require(client.fetch(path), (200, value)),
        }
    if case == "queue":
        began = time.perf_counter_ns()
        enqueue_ns = require(client.fetch("/queue/" + token, "POST"), (202, token))
        text, _ = wait_for(client, "/queue-result/" + token, 8)
        assert text == token, text
        return {"enqueue_ns": enqueue_ns, "delivery_observed_ns": time.perf_counter_ns() - began}
    raise ValueError(case)


def cron_pair(clients, order):
    scheduled = (int(time.time()) // 60 + 1) * 60
    result = {}
    for side in order:
        # Both callbacks target the same UTC minute; comparing server-side stamps
        # keeps the order of these observation requests out of the metric.
        text, _ = wait_for(clients[side], "/cron/" + str(scheduled), 75)
        rows = json.loads(text)
        assert len(rows) == 1 and rows[0]["scheduled"] == scheduled, rows
        lag_ns = round((rows[0]["ran"] - scheduled) * 1_000_000_000)
        assert 0 <= lag_ns <= 8_000_000_000, rows
        result[side] = {"dispatch_and_commit_ns": lag_ns, "scheduled_epoch_s": scheduled,
                        "committed_epoch_s": rows[0]["ran"]}
    return result


def sample_trial(client, case, token, preflight):
    count = 1 if preflight else SAMPLES_PER_TRIAL[case]
    operations = [
        sample(client, case, f"{token}-{index}" if token else None)
        for index in range(count)
    ]
    return {**{key: median(op[key] for op in operations) for key in METRICS[case]}, "operations": operations}


def ready(client):
    end = time.monotonic() + 30
    while time.monotonic() < end:
        try:
            require(client.fetch("/ready"), (200, "ready"))
            return
        except (OSError, AssertionError, http.client.HTTPException):
            client.http.close()
            time.sleep(0.2)
    raise RuntimeError("Application did not answer readiness probe")


def environment(args):
    fixture = hashlib.sha256()
    root = Path(__file__).resolve().parent
    for name in ("compose.yaml", "nginx.conf", "seed.sql", "pgmq.lock", "platform_app.lua", "measure.py",
                 "neocloud/main.luau", "neocloud/neocloud.json"):
        fixture.update(name.encode())
        fixture.update((root / name).read_bytes())
    cpuinfo = Path("/proc/cpuinfo").read_text(encoding="utf-8")
    cpu_model = next((line.split(":", 1)[1].strip() for line in cpuinfo.splitlines()
                      if line.startswith(("model name", "Processor", "CPU part"))), platform.machine())
    return {
        "runner": args.runner, "fixture": fixture.hexdigest(), "machine": platform.machine(), "cpu_model": cpu_model,
        "affinity": sorted(os.sched_getaffinity(0)), "runtime_cpus": args.runtime_cpus, "postgres_cpu": args.postgres_cpu,
        "python": platform.python_version(), "openresty": subprocess.check_output(
            ["/usr/local/openresty/bin/openresty", "-V"], stderr=subprocess.STDOUT, text=True),
    }


def valid_report(report):
    cases = report["cases"]
    if report["errors"] or set(cases) != set(report["selection"]) or not cases:
        return False
    for case, sides in cases.items():
        if set(sides) != set(SIDES):
            return False
        for measurements in sides.values():
            if len(measurements) != report["rounds"]:
                return False
            for row in measurements:
                metrics = METRICS[case]
                if not metrics <= row.keys() or any(type(row[key]) is not int or row[key] < 0 for key in metrics):
                    return False
                if case != "cron":
                    operations = row.get("operations", [])
                    if len(operations) != SAMPLES_PER_TRIAL[case] or any(
                        set(item) != metrics or any(type(value) is not int or value < 0 for value in item.values())
                        for item in operations
                    ):
                        return False
                    if any(row[key] != median(item[key] for item in operations) for key in metrics):
                        return False
    return True


def medians(cases):
    return {case: {
        side: {key: median(row[key] for row in rows) for key in sorted(METRICS[case])}
        for side, rows in sides.items()
    } for case, sides in cases.items()}


def grade(previous, current, tolerance):
    if not all(valid_report(item) for item in (previous, current)):
        return ["Incomplete or failed platform samples"]
    if any(previous[key] != current[key] for key in ("schema", "environment", "rounds", "selection")):
        return ["Platform baseline requires the same fixture, runner, rounds and case selection"]
    if current["rounds"] < 3:
        return ["Grading requires at least three paired trials"]
    problems = []
    before = medians(previous["cases"])
    after = medians(current["cases"])
    for case, sides in after.items():
        for side, metrics in sides.items():
            for key, value in metrics.items():
                old = before[case][side][key]
                change = value - old if side == "neocloud" else abs(value - old)
                if change > old * tolerance + FLOOR_NS.get(key, 1_000_000):
                    problems.append(f"{case}/{side}/{key}: {old / 1e6:.3f} ms became {value / 1e6:.3f} ms")
    return problems


def measure(args):
    out = Path("/out")
    clients = {side: Client(side) for side in SIDES}
    cases = list(dict.fromkeys(args.case or CASES))
    summary = {"schema": 1, "source": args.revision, "environment": environment(args),
               "rounds": args.rounds, "selection": cases, "cases": {}, "errors": {}}
    for client in clients.values():
        ready(client)
    with (out / "platform-trials.jsonl").open("w", encoding="utf-8") as raw:
        for case in cases:
            observations = {side: [] for side in SIDES}
            for index in range(args.rounds + 1):
                order = SIDES if index % 2 else SIDES[::-1]
                token = uuid.uuid4().hex if case in {"kv", "queue"} else None
                receipt = {"case": case, "round": index, "preflight": index == 0,
                           "order": order, "token": token, "measurements": {}}
                try:
                    if case == "cron":
                        receipt["measurements"] = cron_pair(clients, order)
                    else:
                        for side in order:
                            receipt["measurements"][side] = sample_trial(clients[side], case, token, index == 0)
                except (OSError, ValueError, AssertionError, http.client.HTTPException) as error:
                    receipt["error"] = str(error)
                    summary["errors"][case] = str(error)
                raw.write(json.dumps(receipt) + "\n")
                raw.flush()
                if "error" in receipt:
                    print(case, receipt["error"], flush=True)
                    break
                if index:
                    for side, metrics in receipt["measurements"].items():
                        observations[side].append(metrics)
            if case not in summary["errors"]:
                summary["cases"][case] = observations
                print(case, medians({case: observations})[case], flush=True)
    (out / "baseline.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    problems = [f"{case}: {error}" for case, error in summary["errors"].items()]
    if not problems and not valid_report(summary):
        problems.append("Incomplete platform samples")
    if args.baseline:
        previous = json.loads(args.baseline.read_text(encoding="utf-8"))
        problems.extend(grade(previous, summary, args.tolerance))
    (out / "gate.json").write_text(json.dumps({"passed": not problems, "problems": problems}, indent=2) + "\n", encoding="utf-8")
    for problem in problems:
        print(problem, flush=True)
    return int(bool(problems))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", action="append", choices=CASES)
    parser.add_argument("--rounds", type=int, default=20)
    parser.add_argument("--runner")
    parser.add_argument("--revision", required=True)
    parser.add_argument("--runtime-cpus", required=True)
    parser.add_argument("--postgres-cpu", required=True)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--tolerance", type=float, default=0.15)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("Rounds must be positive")
    if args.baseline and (not args.runner or args.rounds < 3):
        parser.error("Grading requires a runner identifier and at least three rounds")
    if not 0 <= args.tolerance < 1:
        parser.error("Tolerance must be in [0, 1)")
    raise SystemExit(measure(args))
