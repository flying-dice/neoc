#!/usr/bin/env python3
"""Build immutable neoc snapshots, profile public Luau calls and compare paired samples."""
import argparse
import hashlib
import json
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROFILE = "profiling"
MAX_ITERATIONS = 1_000_000
ROUNDS = 7
TARGET_NS = 100_000_000
RUST_PANIC = re.compile(r"^thread '[^\r\n]+'(?: \(\d+\))? panicked at ", re.MULTILINE)


def output(*args, cwd=ROOT):
    return subprocess.check_output(args, cwd=cwd, text=True).strip()


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            sha.update(block)
    return sha.hexdigest()


def write_json(path, data):
    with path.open("x") as handle:
        json.dump(data, handle, indent=2)
        handle.write("\n")


def build(destination):
    if not destination.parent.is_dir() or destination.exists():
        raise ValueError("choose a new snapshot directory under an existing parent")
    if output("git", "status", "--porcelain"):
        raise ValueError("commit the code and fixtures locally before building a snapshot")
    revision = output("git", "rev-parse", "HEAD")
    settings = dict(profile=PROFILE, rustc=output("rustc", "-vV"), cargo=output("cargo", "-V"),
                    flags={k: v for k, v in os.environ.items() if k in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_TARGET") or k.startswith("CARGO_PROFILE_")})
    # Cargo reports the actual executable even with a custom target directory or target triple.
    messages = output("cargo", "build", "--locked", "--profile", PROFILE, "-p", "neoc", "--bin", "neoc",
                      "--message-format=json-render-diagnostics")
    binary = next(Path(m["executable"]) for m in map(json.loads, messages.splitlines())
                  if m.get("executable") and m["target"]["name"] == "neoc")
    if output("git", "rev-parse", "HEAD") != revision or output("git", "status", "--porcelain"):
        raise ValueError("source changed while compiling")
    with tempfile.TemporaryDirectory(dir=destination.parent) as staging:
        folder = Path(staging) / "snapshot"
        folder.mkdir()
        shutil.copy2(binary, folder / "neoc")
        write_json(folder / "build.json", dict(commit=revision, sha256=digest(folder / "neoc"), settings=settings))
        folder.rename(destination)


def snapshot(folder):
    meta = json.loads((folder / "build.json").read_text())
    if meta["sha256"] != digest(folder / "neoc"):
        raise ValueError(f"binary has changed: {folder}")
    return meta


def write_driver(folder, module):
    name = re.fullmatch(r"@neoc/([a-z][a-z0-9_]*)", module)
    if not name:
        raise ValueError(f"invalid module name: {module}")
    # a case keeps the file name it had before the rename to @neoc/*: std-fs.luau, lib-json.luau
    fixture = next((HERE / "cases").glob(f"*-{name[1]}.luau"), None)
    if fixture is None:
        raise ValueError(f"no benchmark case for {module}")
    driver = folder / (fixture.stem + ".luau")
    source = fixture.read_text()
    measure = (HERE / "measure.luau").read_text()
    if source.startswith("-- benchmark-cleanup\n"):
        measure = f"""local cases, cleanup = make_cases()
local function measure(make_cases)
{measure}end
local ok, failure = pcall(measure, function() return cases end)
local cleaned, cleanup_failure = pcall(cleanup)
if not ok then error(failure, 0) end
if not cleaned then error(cleanup_failure, 0) end
"""
    driver.write_text(f"local function make_cases()\n{source}\nend\n{measure}")
    return driver


def command(binary, driver, module, case, iterations, grants):
    allow = ",".join(dict.fromkeys([module, "@neoc/time", *grants]))
    return [str(binary), "run", "--allow", allow, str(driver), str(case), str(iterations)]


def trial(binary, driver, module, case, iterations, grants):
    # Profiling is a separate invocation. Even an inherited OTLP endpoint changes hot-path costs.
    env = {k: v for k, v in os.environ.items() if k not in ("NEOC_TRACE_ENDPOINT", "NEOC_TRACE_BRIDGE")}
    try:
        result = subprocess.run(command(binary, driver, module, case, iterations, grants),
                                env=env, cwd=driver.parent, capture_output=True,
                                encoding="utf-8", errors="replace", timeout=90)
    except subprocess.TimeoutExpired as failure:
        if failure.stderr:
            print(failure.stderr.decode("utf-8", errors="replace"), end="", file=sys.stderr, flush=True)
        raise
    if result.stderr:
        print(result.stderr, end="", file=sys.stderr, flush=True)
    result.check_returncode()
    if RUST_PANIC.search(result.stderr):
        raise ValueError(f"{module} case {case} emitted a Rust panic on standard error")
    return result.stdout.strip()


def calibrate(sample, limit, target_ns=TARGET_NS):
    count = 1
    while True:
        elapsed = max(1, int(sample(count)))
        if elapsed >= target_ns // 4 or count == limit:
            return max(1, min(limit, round(count * target_ns / elapsed)))
        count = min(limit, count * 8)


def host_info():
    cpu = platform.processor()
    if sys.platform == "darwin":
        cpu = output("sysctl", "-n", "machdep.cpu.brand_string")
    elif Path("/proc/cpuinfo").exists():
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            if line.startswith("model name"):
                cpu = line.split(":", 1)[1].strip()
                break
    limits = {}
    for name in ("cpu.max", "memory.max"):
        path = Path("/sys/fs/cgroup") / name
        if path.is_file():
            limits[name] = path.read_text().strip()
    return dict(os=platform.platform(), machine=platform.machine(), cpu=cpu, logical_cpus=os.cpu_count(),
                affinity=sorted(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else None,
                cgroup_limits=limits)


def gain_pct(pair):
    return 100 * (pair["baseline"] - pair["candidate"]) / pair["baseline"]


def decision(cases, *, control):
    if control:
        return "stable" if all(abs(c["gain_pct"]) <= 5 for c in cases.values()) else "noisy"
    primary, *guards = cases.values()
    keep = primary["gain_pct"] >= 5 and primary["faster_pairs"] >= 6 and all(
        g["gain_pct"] >= -5 for g in guards)
    return "keep" if keep else "review"


def compare(args):
    if args.sample_ms < 1:
        raise ValueError("sample duration must be positive")
    if args.max_iterations < 1:
        raise ValueError("max iterations must be positive")
    if args.out.exists():
        raise ValueError("use a new report path")
    builds = {name: snapshot(getattr(args, name)) for name in ("baseline", "candidate")}
    if builds["baseline"]["settings"] != builds["candidate"]["settings"]:
        raise ValueError("use matching compiler versions, profiles and build flags")
    control = args.control is None and builds["baseline"]["sha256"] == builds["candidate"]["sha256"]
    host = host_info()
    calibration = None
    if not control:
        if not args.control:
            raise ValueError("first compare the baseline to itself, then supply that report with --control")
        calibration = json.loads(args.control.read_text())
        if not (calibration["control"] and calibration["host"] == host and
                calibration["builds"]["baseline"]["sha256"] == builds["baseline"]["sha256"] and
                calibration["grants"] == args.grant and calibration["rounds"] == ROUNDS and
                calibration["target_sample_ms"] == args.sample_ms and
                calibration.get("max_iterations", MAX_ITERATIONS) == args.max_iterations):
            raise ValueError("control report must use this baseline, host and grants")
    report = dict(host=host, control_sha256=digest(args.control) if calibration else None,
                  control=control, builds=builds, target_sample_ms=args.sample_ms,
                  grants=args.grant, rounds=ROUNDS, max_iterations=args.max_iterations, modules={})
    with tempfile.TemporaryDirectory() as tmp:
        for module in args.module:
            driver = write_driver(Path(tmp), module)
            def sample(side, case, count):
                return trial(getattr(args, side) / "neoc", driver, module, case, count, args.grant)
            names = sample("baseline", 0, 1).splitlines()
            if len(set(names)) != len(names) or names != sample("candidate", 0, 1).splitlines():
                raise ValueError("fixture must expose the same uniquely named cases in both binaries")
            if calibration:
                previous = calibration["modules"][module]
                if previous["decision"] != "stable" or previous["driver_sha256"] != digest(driver):
                    raise ValueError(f"rerun baseline control for {module} with the current fixture on a quiet host")
            cases = {}
            for index, name in enumerate(names, 1):
                count = calibrate(lambda n: sample("baseline", index, n), args.max_iterations, args.sample_ms * 1_000_000)
                pairs = []
                for n in range(ROUNDS):
                    order = ["baseline", "candidate"] if n % 2 == 0 else ["candidate", "baseline"]
                    pairs.append({side: int(sample(side, index, count)) for side in order})
                gains = [gain_pct(p) for p in pairs]
                cases[name] = dict(iterations=count, pairs_ns=pairs, gain_pct=statistics.median(gains),
                                   faster_pairs=sum(g > 0 for g in gains))
            result = decision(cases, control=control)
            report["modules"][module] = dict(driver_sha256=digest(driver), decision=result, cases=cases)
            print(module, result, {k: round(v["gain_pct"], 2) for k, v in cases.items()}, flush=True)
    write_json(args.out, report)
    return int(any(m["decision"] in ("review", "noisy") for m in report["modules"].values()))


# a module's name as scripts require it (`@neoc/json`), as it is registered with `#[mlua_ir::module("@neoc/json")]`
REGISTRATION = re.compile(r'^\s*#\[mlua_ir::module\("(@neoc/[a-z0-9_]+)"\)', re.M)
# the names before the rename to @neoc/* (`std:fs`, `lib:json`), under which the dated results were recorded
FORMER_NAME = re.compile(r"(?:std|lib):([a-z0-9_]+)")


def registrations():
    """Every module neoc's crates register, by the name scripts require it."""
    modules = set()
    for directory in ("neoc-vm-std", "neoc-vm-lib"):
        for source in (ROOT / "crates" / directory).rglob("*.rs"):
            modules.update(REGISTRATION.findall(source.read_text()))
    return modules


def current_name(module):
    """A module's name today: a result recorded as `lib:json` measured `@neoc/json`."""
    former = FORMER_NAME.fullmatch(module)
    return f"@neoc/{former[1]}" if former else module


def inventory(pending):
    measured = set()
    for report in (HERE / "results").glob("*/comparison.json"):
        measured.update(map(current_name, json.loads(report.read_text())["modules"]))
    for module in sorted(registrations()):
        if not pending or module not in measured:
            print(module, "measured" if module in measured else "unmeasured", sep="\t")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    listing = commands.add_parser("list")
    listing.add_argument("--pending", action="store_true")
    b = commands.add_parser("build")
    b.add_argument("destination", type=Path)
    c = commands.add_parser("compare")
    for key in ("baseline", "candidate", "out"):
        c.add_argument("--" + key, required=True, type=Path)
    c.add_argument("--sample-ms", type=int, default=TARGET_NS // 1_000_000,
                   help="target duration for a measured sample, subject to the operation limit")
    c.add_argument("--max-iterations", type=int, default=MAX_ITERATIONS,
                   help="maximum calls in each calibration and timed sample")
    c.add_argument("--control", type=Path)
    c.add_argument("--module", action="append", required=True)
    c.add_argument("--grant", action="append", default=[])
    p = commands.add_parser("profile")
    p.add_argument("snapshot", type=Path)
    p.add_argument("module")
    p.add_argument("out", type=Path)
    p.add_argument("--case", type=int, default=1)
    p.add_argument("--iterations", type=int, required=True)
    p.add_argument("--grant", action="append", default=[])
    args = parser.parse_args()
    if args.action == "list":
        inventory(args.pending)
    elif args.action == "build":
        build(args.destination.resolve())
    elif args.action == "compare":
        args.baseline, args.candidate = args.baseline.resolve(), args.candidate.resolve()
        return compare(args)
    else:
        snapshot(args.snapshot)
        if args.case < 1 or args.iterations < 1:
            raise ValueError("case and iterations must be positive")
        with tempfile.TemporaryDirectory() as tmp:
            driver = write_driver(Path(tmp), args.module)
            launcher = ROOT / "crates/neocloud/benchmarks/diagnostics/cpu.sh"
            subprocess.run([launcher, args.out.resolve(), *command(args.snapshot.resolve() / "neoc", driver,
                           args.module, args.case, args.iterations, args.grant)], check=True, cwd=tmp)
    return 0


if __name__ == "__main__":
    sys.exit(main())
