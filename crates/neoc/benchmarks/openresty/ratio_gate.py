"""Grade a paired workload against the OpenResty reference: ratio = neoc time / reference time, from one paired run.

The product's performance criterion, in one place: a workload fails above MAX_RATIO and warns above WARN_RATIO
(the same semantics as the module kit's `max_ratio` and `warn_ratio`: the bound itself still passes). A comparison
may tighten the bounds through its configuration, and a looser value is refused. A workload with no usable
reference time is "not comparable": it is listed, never passed as if it had been graded.
"""
import math
import os

MAX_RATIO = 1.5
WARN_RATIO = 1.1


def bounds(config=None):
    """The (fail, warn) bounds: the defaults, or tighter ones from `config` ({"max_ratio", "warn_ratio"})."""
    config = config or {}
    fail = config.get("max_ratio", MAX_RATIO)
    warn = config.get("warn_ratio", WARN_RATIO)
    for name, value in (("max_ratio", fail), ("warn_ratio", warn)):
        if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value) or value <= 0:
            raise ValueError(f"{name} must be a positive number, got {value!r}")
    if fail > MAX_RATIO or warn > WARN_RATIO:
        raise ValueError(f"refusing looser bounds than the criterion: max_ratio <= {MAX_RATIO}, warn_ratio <= {WARN_RATIO}")
    if warn > fail:
        raise ValueError("warn_ratio must not exceed max_ratio")
    return float(fail), float(warn)


def ratio_of(neoc, reference):
    """neoc time / reference time, or None when either is missing or not a positive number."""
    for value in (neoc, reference):
        if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value) or value <= 0:
            return None
    return neoc / reference


def verdict(ratio, config=None):
    """'pass', 'warn', 'fail' or 'not comparable' for one workload's ratio."""
    fail, warn = bounds(config)
    if ratio is None or isinstance(ratio, bool) or not isinstance(ratio, (int, float)) or not math.isfinite(ratio) or ratio <= 0:
        return "not comparable"
    if ratio > fail:
        return "fail"
    if ratio > warn:
        return "warn"
    return "pass"


def grade_ratios(ratios, config=None):
    """Grade {workload: ratio or None}. Returns failures, warnings and not-comparable names, as messages."""
    fail, warn = bounds(config)
    result = {"max_ratio": fail, "warn_ratio": warn, "failures": [], "warnings": [], "not_comparable": [], "passed": []}
    for name, ratio in ratios.items():
        status = verdict(ratio, config)
        if status == "fail":
            result["failures"].append(f"{name}: neoc is {ratio:.2f}x the OpenResty reference, over the {fail}x limit")
        elif status == "warn":
            result["warnings"].append(f"{name}: neoc is {ratio:.2f}x the OpenResty reference, over {warn}x (fails above {fail}x)")
        elif status == "pass":
            result["passed"].append(name)
        else:
            result["not_comparable"].append(f"{name}: no reference time to compare with")
    return result


def problems(result):
    """The failures that stop a lane: any workload over the limit, and a lane with nothing comparable at all."""
    found = list(result["failures"])
    if not (result["failures"] or result["warnings"] or result["passed"]):
        found.append("not comparable: no workload has a reference time")
    return found


def announce(lane, result, out=print):
    """Print the verdicts; a warning is also a `::warning` annotation under GitHub Actions."""
    actions = os.environ.get("GITHUB_ACTIONS") == "true"
    for line in result["warnings"]:
        out(f"::warning title=OpenResty ratio ({lane})::{line}" if actions else f"warning: {lane}: {line}")
    for line in result["not_comparable"]:
        out(f"not comparable: {lane}: {line}")
