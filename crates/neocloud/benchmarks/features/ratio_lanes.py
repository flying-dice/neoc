"""Grade the paired lanes' neoc/OpenResty ratios against the criterion (fail above 1.5x, warn above 1.1x).

Each lane keeps its own self-baseline comparison; this is the second, independent verdict, taken from one paired
run and read by every consumer (hosted grading, `bench.py compare`) through the bounds in ratio_gate.
"""
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "neoc/benchmarks/openresty"))
import ratio_gate

# The cron metric spans a scheduler wake whose alignment differs by design (a whole UTC second in NeoCloud,
# a millisecond timer in OpenResty), so it has no like-for-like reference.
NO_REFERENCE = {("cron", "dispatch_and_commit_ns")}


def cli_ratios(report):
    """{case: neoc/OpenResty median paired ratio} from a CLI lane report or one case's summary."""
    cases = report["cases"] if "cases" in report else {report.get("case", "cli"): report}
    return {name: (row.get("median_ratio") if row.get("valid") else None) for name, row in cases.items()}


def platform_ratios(report):
    """{case/metric: median over rounds of neocloud/openresty} from a platform report."""
    ratios = {}
    for case, sides in report["cases"].items():
        for metric in sorted(key for key in set(sides["neocloud"][0]) & set(sides["openresty"][0]) if key.endswith("_ns")):
            pairs = [ratio_gate.ratio_of(a[metric], b[metric]) for a, b in zip(sides["neocloud"], sides["openresty"])]
            ratios[f"{case}/{metric}"] = (None if (case, metric) in NO_REFERENCE or None in pairs or not pairs
                                          else median(pairs))
    return ratios


def modules_ratios(report):
    import paired
    return {name: paired.metrics(row)["paired_cost_ratio"] for name, row in report["cases"].items()}


def grade(lane, ratios):
    result = ratio_gate.grade_ratios(ratios)
    ratio_gate.announce(lane, result)
    return result
