"""Compare matched ten-app trials and show per-app interference."""
import json
from pathlib import Path
from statistics import median
import sys

RUNTIMES = ("neocloud", "openresty")
NAMES = {"neocloud": "NeoCloud", "openresty": "OpenResty"}
PROFILES = ("clean", "noisy")
APPS = tuple(f"tenant{i:02}" for i in range(1, 11))


def read_trials(path):
    if path.is_file():
        trials = json.loads(path.read_text())["trials"]
    else:
        trials = [json.loads(file.read_text()) for file in sorted(path.glob("*.json"))]
    if not trials or any(not trial["neighbours"]["latency"] for trial in trials):
        raise SystemExit("Expected complete trials with foreground neighbour samples")
    groups = {
        (runtime, profile): [trial for trial in trials
                             if (trial["runtime"], trial["profile"]) == (runtime, profile)]
        for runtime in RUNTIMES for profile in PROFILES
    }
    signatures = [sorted((t["seed"], t["rate"], t["seconds"], t.get("foreground_vus"),
                          t.get("noise_operation", "cpu"), t.get("openresty_topology", "shared")) for t in batch)
                  for batch in groups.values()]
    if not signatures[0] or any(sig != signatures[0] for sig in signatures):
        raise SystemExit("Expected matched traffic settings for both profiles and runtimes")
    noise_counts = {trial["noise_vus"] for trial in trials if trial["profile"] == "noisy"}
    if len(noise_counts) != 1:
        raise SystemExit("Expected the same noisy client count for all noisy trials")
    return groups


def rps(batch, field):
    return median((t[field]["total"] - t[field]["errors"]) / t["seconds"] for t in batch)


def latency(batch, scope, metric):
    return median(scope(t)["latency"][metric] for t in batch)


def print_report(groups):
    settings = groups["neocloud", "noisy"][0]
    operation = {"cpu": "CPU", "io": "HTTP I/O"}[settings.get("noise_operation", "cpu")]
    print("# Ten apps and one noisy neighbour\n")
    print(f'OpenResty topology: {settings.get("openresty_topology", "shared")}.\n')
    print(f'{len(groups["neocloud", "clean"])} matched {settings["seconds"]} s trials per profile. '
          f'{settings["rate"]} foreground requests/s. The noisy profile adds '
          f'{settings["noise_vus"]} continuous {operation} clients to tenant10.\n')
    print("| Runtime | Profile | Valid foreground req/s | Foreground errors | Dropped arrivals |"
          " Nine-app p50 | Nine-app p95 | Nine-app p99 | Noisy req/s | Noisy p95 | Noisy errors |")
    print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for runtime in RUNTIMES:
        for profile in PROFILES:
            batch = groups[runtime, profile]
            foreground_errors = sum(t["foreground"]["errors"] for t in batch)
            noise_errors = sum(t["noise"]["errors"] for t in batch)
            dropped = sum(t["dropped"] for t in batch)
            p50, p95, p99 = (latency(batch, lambda t: t["neighbours"], key)
                              for key in ("med", "p(95)", "p(99)"))
            noise_p95 = "—"
            if profile == "noisy":
                noise_p95 = f'{latency(batch, lambda t: t["noise"], "p(95)"):.3f} ms'
            print(f"| {NAMES[runtime]} | {profile} | {rps(batch, 'foreground'):.0f} | {foreground_errors} | "
                  f"{dropped} | {p50:.3f} ms | {p95:.3f} ms | {p99:.3f} ms | "
                  f"{rps(batch, 'noise'):.1f} | {noise_p95} | {noise_errors} |")
    print("\n## Foreground measurements by app\n")
    print("Each cell shows valid requests/s, p95 and p99.\n")
    print("| App | NeoCloud clean | NeoCloud noisy | OpenResty clean | OpenResty noisy |")
    print("| --- | ---: | ---: | ---: | ---: |")
    for app in APPS:
        values = []
        for runtime in RUNTIMES:
            for profile in PROFILES:
                batch = groups[runtime, profile]
                p95, p99 = (latency(batch, lambda t: t["per_app"][app], key) for key in ("p(95)", "p(99)"))
                good = median((t["per_app"][app]["total"] - t["per_app"][app]["errors"]) / t["seconds"] for t in batch)
                values.append(f"{good:.1f}/s · {p95:.3f} ms · {p99:.3f} ms")
        print("| " + " | ".join([app, *values]) + " |")


if __name__ == "__main__":
    print_report(read_trials(Path(sys.argv[1])))
