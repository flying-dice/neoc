"""Grade the paired lanes' neoc/OpenResty ratios against the criterion (fail above 1.5x, warn above 1.1x).

Each lane keeps its own self-baseline comparison; this is the second, independent verdict, taken from one paired
run and read by every consumer (hosted grading, `bench.py compare`) through the bounds in ratio_gate.
"""
import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent

sys.path.insert(0, str(HERE.parents[2] / "neoc/benchmarks/openresty"))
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


def gated_comparisons(manifest=None):
    """The comparisons a story's performance criterion names: the `paired-reference-lane` entries of features.json,
    followed to the comparisons that list their criterion. The one source of truth for what can fail a lane."""
    manifest = manifest or json.loads((HERE / "features.json").read_text(encoding="utf-8"))
    criteria = {ref for ref, gap in manifest["gaps"].items() if gap["kind"] == "paired-reference-lane"}
    return {name for name, comparison in manifest["comparisons"].items() if criteria & set(comparison["criteria"])}


def comparison_of(lane, workload):
    """The features.json comparison a lane's workload belongs to, or None (module workloads have no comparison)."""
    if lane == "cli":
        return workload
    if lane == "platform":
        return "platform-" + workload.split("/")[0]
    return None


def grade(lane, ratios, manifest=None):
    comparisons = gated_comparisons(manifest)
    gated = {name for name in ratios if comparison_of(lane, name) in comparisons}
    result = ratio_gate.grade_ratios(ratios, gated=gated)
    ratio_gate.announce(lane, result)
    return result
