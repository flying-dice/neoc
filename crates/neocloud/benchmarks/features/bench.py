#!/usr/bin/env python3
"""Collect, time and compare requirement-driven neoc and NeoCloud workloads."""
from __future__ import annotations

import argparse
from collections import Counter, defaultdict
from contextlib import nullcontext
import csv
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
SPEC = REPO / "spec"
OPENRESTY = HERE.parent / "openresty"
import ratio_lanes  # noqa: E402  (beside this file; puts the shared ratio_gate on the path)

SUITES = {
    "embedding": ["neoc/test_019_embed_the_runtime.py",
                  "neoc/test_025_workers_inherit_permissions.py::test_a_worker_of_an_embedder_is_built_with_the_embedders_choices"],
    "neoc": ["neoc"],
    "neoc-host": [
        "neoc/test_002_decide_at_a_permission_prompt.py::test_the_prompt_names_the_module_the_call_site_and_goes_to_stderr",
        "neoc/test_004_refuse_clearly_without_a_terminal.py::test_with_no_terminal_an_unallowed_module_does_not_wait_for_input",
        "neoc/test_013_build_a_native_module_with_cargo.py::test_a_scaffolded_crate_builds_with_cargo_build_release_and_neoc_runs_it",
        "neoc/test_013_build_a_native_module_with_cargo.py::test_neoc_module_dependency_is_a_relative_path_inside_a_checkout",
    ],
    "neocloud-api": ["neocloud", "--ignore=neocloud/ui", "--ignore=neocloud/test_001_bundled_offline.py"],
    "neocloud-ui": ["neocloud/ui"],
    "neocloud-offline": ["neocloud/test_001_bundled_offline.py"],
    "neocloud-embedded": [
        "neocloud/test_001_one_node.py::test_first_start_downloads_the_database_server_once",
        "neocloud/test_001_one_node.py::test_node_answers_on_every_surface_within_the_start_bounds",
        "neocloud/test_001_one_node.py::test_default_listen_address_is_loopback_8080",
        "neocloud/test_001_one_node.py::test_state_survives_a_restart",
        "neocloud/test_001_one_node.py::test_a_setting_is_a_flag_or_an_environment_variable_and_empty_means_unset",
        "neocloud/test_001_one_node.py::test_an_empty_numeric_setting_means_unset",
        "neocloud/test_001_one_node.py::test_a_node_stops_on_a_signal_and_stops_its_database",
        "neocloud/test_008_dev.py",
        "neocloud/test_015_add_from_releases.py::test_the_token_is_encrypted_even_without_a_cluster_key_on_a_single_node",
        "neocloud/test_025_vars_secrets.py::test_a_single_node_with_no_cluster_key_makes_one_and_encrypts",
        "neocloud/test_037_health_and_auth.py::test_a_loopback_node_does_not_warn",
    ],
}
FEATURES = HERE / "features.json"
SCHEMA = 1
# Gherkin features written next to a README, one runner per surface: neoc's on cucumber-rs, NeoCloud's (API and console) on
# Karate (crates/neocloud/features/run.sh)
GHERKIN = {"neoc": [REPO / "crates/neoc/features"],
           "neocloud": [REPO / "crates/neocloud/console/features", REPO / "crates/neocloud/features"]}


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def write(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def process(command, cwd, environment, log, stream=True):
    token = environment.get("GITHUB_TOKEN")
    with log.open("w", encoding="utf-8") as saved:
        print("$", " ".join(command), flush=True)
        with subprocess.Popen(command, cwd=cwd, env=environment, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, text=True, errors="replace") as proc:
            for line in proc.stdout:
                if token:
                    line = line.replace(token, "[redacted]")
                if stream:
                    print(line, end="", flush=True)
                saved.write(line)
                saved.flush()
            return proc.wait()


def pytest_run(out, suite, extra, collect=False):
    out.mkdir(parents=True)
    env = os.environ.copy()
    if suite != "neocloud-embedded":
        env.pop("GITHUB_TOKEN", None)
    env["NEOC_FEATURE_RECEIPTS"] = str(out)
    env["PYTHONPATH"] = os.pathsep.join(filter(None, (str(HERE), env.get("PYTHONPATH"))))
    paths = SUITES[suite] if suite else ["neoc", "neocloud"]
    command = [sys.executable, "-B", "-m", "pytest", "-p", "feature_receipts", "-p", "no:cacheprovider", "-q", *paths]
    if collect:
        command.append("--collect-only")
    home = tempfile.TemporaryDirectory(prefix="neocloud-embedded-") if suite == "neocloud-embedded" else nullcontext(None)
    with home as isolated_home:
        if isolated_home:
            env["HOME"] = isolated_home
            env["NEOC_FEATURE_EMBEDDED_HOME_ISOLATED"] = "1"
        code = process(command + extra, SPEC, env, out / "pytest.log", stream=not collect)
    path = out / "selection.json"
    return code, read(path) if path.exists() else None


# A step that asserts a duration budget: Karate's `assert responseTime < N` or `eval within(started, N)`, cucumber-rs's
# `Then it finishes within N ms`. A scenario with one is timed by its own budget (see the features' README).
BUDGET_STEP = re.compile(r"\bresponseTime\s*<|\bwithin\(|\bfinishes within \d+ ms\b")


def gherkin_items(project, folders):
    """The scenarios of Gherkin feature files as collected items, the way pytest's story markers give them.

    A feature is one story: its `@story-<id>` tag, and a link to the story file in its description. Each scenario
    carries the criteria it checks as `@ac-<n>` (the feature's story) or `@ac-<id>-<n>` (another story it also
    covers); a Rule's tags apply to its scenarios. Karate fails a scenario on a step it cannot run, so a scenario here is a spec.
    """
    items = []
    for folder in folders:
        for path in sorted(folder.glob("*.feature")):
            name = path.relative_to(REPO).as_posix()
            story = None
            link = False
            feature_tags, rule_tags, pending = [], [], []
            seen = set()
            current = None
            for number, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                line = raw.strip()
                if line.startswith("@"):
                    pending += line.split()
                elif line.startswith("Feature:"):
                    feature_tags, pending = pending, []
                    found = [tag[len("@story-"):] for tag in feature_tags if tag.startswith("@story-")]
                    if len(found) != 1 or not re.fullmatch(r"\d{3}", found[0]):
                        raise ValueError(f"{name}: a feature is one story: give it exactly one @story-<id> tag")
                    story = found[0]
                elif line.startswith("Rule:"):
                    rule_tags, pending = pending, []
                elif line.startswith(("Scenario:", "Scenario Outline:", "Example:")):
                    title = line.split(":", 1)[1].strip()
                    tags, pending = feature_tags + rule_tags + pending, []
                    refs = set()
                    for tag in tags:
                        match = re.fullmatch(r"@ac-(?:(\d{3})-)?(\d+)", tag)
                        if match:
                            refs.add(f"{project}/{match.group(1) or story}/{int(match.group(2))}")
                    if not refs:
                        raise ValueError(f"{name}:{number}: scenario {title!r} names no criterion (@ac-<n>)")
                    if title in seen:
                        raise ValueError(f"{name}:{number}: duplicate scenario {title!r}")
                    seen.add(title)
                    current = {"nodeid": f"{name}::{title}", "criteria": sorted(refs), "budget": False}
                    items.append(current)
                elif current and not line.startswith("#") and BUDGET_STEP.search(line):
                    current["budget"] = True
                elif story and not link and f"stories/{story}-" in line and line.endswith(".md)"):
                    link = (REPO / "crates" / project / "requirements" / "stories" / line.rsplit("/", 1)[1][:-1]).is_file() or None
                    if not link:
                        raise ValueError(f"{name}:{number}: the story link points to no story file")
            if story is None or not link:
                raise ValueError(f"{name}: needs a Feature and a link to its story in the description")
    return items


def criterion_id(ref):
    project, story, criterion = ref
    return f"{project}/{story}/{criterion}"


def criterion_ref(text):
    project, story, criterion = text.split("/")
    return [project, story, int(criterion)]


def verify_keys(description, expected, actual):
    missing = sorted(set(expected) - set(actual))
    extra = sorted(set(actual) - set(expected))
    if missing or extra:
        raise ValueError(f"{description}: missing {missing}, unexpected {extra}")


def build_inventory(manifest, selection):
    sys.path.insert(0, str(SPEC))
    from harness.traceability import all_stories, vault

    stories = {}
    criteria = {}
    by_test = {}
    for item in selection["items"]:
        by_test[item["nodeid"]] = {criterion_id(ref) for ref in item["criteria"]}
        for ref in by_test[item["nodeid"]]:
            criteria.setdefault(ref, []).append(item["nodeid"])
    for project in ("neoc", "neocloud"):
        product_stories = {story.sid: story for story in all_stories(project)}
        index = (vault(project) / "index.md").read_text(encoding="utf-8")
        indexed = re.findall(r"\]\(stories/(\d{3}-[^)]+\.md)\)", index)
        verify_keys(f"{project} requirements index", [s.path.name for s in product_stories.values()], indexed)
        verify_keys(f"{project} story inventory", product_stories, manifest["stories"][project])
        for sid, story in product_stories.items():
            path = story.path.relative_to(REPO).as_posix()
            key = f"{project}/{sid}"
            stories[key] = {
                "title": story.title,
                "requirement": path,
                "vault_status": story.status,
                "comparison_scope": manifest["stories"][project][sid],
                "criteria": [
                    {"id": ref, "text": text, "tests": criteria.get(ref, []), "gap": manifest["gaps"].get(ref),
                     "spec_scope": manifest["partial_specs"].get(ref)}
                    for number, text in enumerate(story.criteria, 1)
                    for ref in (f"{key}/{number}",)
                ],
            }
    all_criteria = {ac["id"]: ac for story in stories.values() for ac in story["criteria"]}
    if not set(criteria) <= set(all_criteria):
        raise ValueError("Collection has unknown criteria: " + ", ".join(sorted(set(criteria) - set(all_criteria))))
    if set(manifest["partial_specs"]) - set(criteria):
        raise ValueError("Partial spec entries must refer to a collected criterion")
    verify_keys("Criteria without a collected spec",
                {ref for ref, ac in all_criteria.items() if not ac["tests"]}, manifest["gaps"])
    for ref, gap in manifest["gaps"].items():
        if gap["kind"] not in {"external-release-workflow", "external-release-assets", "documentation", "paired-reference-lane"} or not gap["reason"]:
            raise ValueError(f"{ref}: missing coverage classification or reason")
        if gap.get("related_spec") and gap["related_spec"] not in by_test:
            raise ValueError(f"{ref}: related test was not collected")
        if gap.get("document") and not (REPO / gap["document"]).is_file():
            raise ValueError(f"{ref}: coverage note points to a missing document")

    offered = (REPO / "crates/neocloud/crates/domain/src/apis.rs").read_text(encoding="utf-8")
    registered = set(re.findall(r'\bmodule\("(neocloud:[^"]+)"', offered))
    verify_keys("NeoCloud platform module inventory", registered, manifest["platform_modules"])
    for module, detail in manifest["platform_modules"].items():
        if not detail["tests"]:
            raise ValueError(f"{module} has no platform test")
        for nodeid, ref in detail["tests"].items():
            if ref not in by_test.get(nodeid, ()):
                raise ValueError(f"{module}: {nodeid} does not cover {ref}")
        unknown = set(detail["comparisons"]) - set(manifest["comparisons"])
        if unknown:
            raise ValueError(f"{module}: unknown comparisons {sorted(unknown)}")

    for name, detail in manifest["comparisons"].items():
        if not detail["criteria"] or set(detail["criteria"]) - set(all_criteria):
            raise ValueError(f"{name}: comparison must cite existing criteria")
        for path in detail["fixtures"]:
            if not (REPO / path).is_file():
                raise ValueError(f"{name}: missing comparison fixture {path}")
    paired = {ref.rsplit("/", 1)[0] for item in manifest["comparisons"].values() for ref in item["criteria"]}
    verify_keys("Stories with paired cases", paired,
                {story_id for story_id, detail in stories.items() if detail["comparison_scope"]["kind"] == "paired"})
    for story_id, detail in stories.items():
        if detail["comparison_scope"]["kind"] not in {"paired", "analogue", "product-only"}:
            raise ValueError(f"{story_id}: invalid comparison classification")
    return {
        "schema": SCHEMA,
        "stories": stories,
        "platform_modules": manifest["platform_modules"],
        "comparisons": manifest["comparisons"],
    }


def verify_evidence(references):
    for receipt in references.glob("*.source.json"):
        lane = receipt.name.removesuffix(".source.json")
        source = read(receipt)
        files = [(f"{lane}.json", source["snapshot_sha256"])]
        if lane != "modules":
            files.append((f"{lane}.raw.json.gz", source["raw_sha256"]))
        for name, expected in files:
            path = references / name
            if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != expected:
                raise ValueError(f"{name} does not match its GitHub evidence receipt")


def validate(out, manifest):
    code, selection = pytest_run(out / "collection", None, [], collect=True)
    if code or selection is None:
        raise ValueError(f"Spec collection failed ({code}); see {out / 'collection/pytest.log'}")
    budgeted = set()
    for project, folders in GHERKIN.items():
        for item in gherkin_items(project, folders):
            if item["budget"]:
                budgeted.add(item["nodeid"])
            selection["items"].append({"nodeid": item["nodeid"], "criteria": [criterion_ref(c) for c in item["criteria"]]})
    inventory = build_inventory(manifest, selection)
    write(out / "inventory.json", inventory)
    pairs = defaultdict(list)
    for case, comparison in inventory["comparisons"].items():
        for criterion in comparison["criteria"]:
            pairs[criterion].append(case)
    verify_evidence(HERE / "references")
    timings = defaultdict(set)
    for lane in SUITES:
        reference = HERE / "references" / f"{lane}.json"
        if reference.is_file():
            for node, test in read(reference)["tests"].items():
                if test["outcome"] == "PASSED" and test["median_call_ns"] is not None:
                    for ref in test["criteria"]:
                        timings[criterion_id(ref)].add((lane, node))
    with (out / "coverage.csv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(["criterion", "story", "requirement", "acceptance criterion", "collected specs",
                         "specs with accepted GitHub timings", "specs timed by a feature budget", "specs without accepted timings", "reference lanes", "OpenResty workload IDs",
                         "comparison scope", "known coverage limits", "external evidence"])
        for story in inventory["stories"].values():
            for ac in story["criteria"]:
                samples = [(lane, node) for lane, node in timings[ac["id"]] if node in ac["tests"]]
                timed = {node for _, node in samples}
                budget = [node for node in ac["tests"] if node in budgeted and node not in timed]
                gap = ac["gap"] or {}
                writer.writerow([ac["id"], story["title"], story["requirement"], ac["text"],
                                 "\n".join(ac["tests"]), len(timed), "\n".join(budget),
                                 "\n".join(node for node in ac["tests"] if node not in timed and node not in budget),
                                 ", ".join(sorted({lane for lane, _ in samples})), ", ".join(pairs[ac["id"]]),
                                 story["comparison_scope"]["scope"], gap.get("reason") or ac["spec_scope"],
                                 gap.get("external_evidence")])
    criteria = sum(len(story["criteria"]) for story in inventory["stories"].values())
    print(f"Validated {len(inventory['stories'])} stories, {criteria} criteria, "
          f"{len(inventory['platform_modules'])} platform modules and {len(selection['items'])} collected tests "
          f"with {len(manifest['gaps'])} documented coverage gaps.", flush=True)
    return inventory


def phases(path):
    rows = defaultdict(dict)
    for line in path.read_text(encoding="utf-8").splitlines():
        row = json.loads(line)
        nodeid, phase = row["nodeid"], row["phase"]
        if phase in rows[nodeid]:
            raise ValueError(f"Duplicate {phase} receipt for {nodeid}")
        rows[nodeid][phase] = row
    return rows


def summarize(selection, out):
    selected = {item["nodeid"]: item["criteria"] for item in selection["items"]}
    observed = phases(out / "receipts.jsonl")
    if not selected:
        raise ValueError("No feature tests selected")
    verify_keys("Feature receipts", selected, observed)
    records = {}
    for nodeid, criteria in selected.items():
        received = observed[nodeid]
        setup = received.get("setup")
        teardown = received.get("teardown")
        call = received.get("call")
        if not setup or not teardown or (setup["outcome"] == "PASSED" and call is None):
            raise ValueError(f"Incomplete execution phases for {nodeid}")
        expected_phases = {"setup", "teardown"}
        if setup["outcome"] == "PASSED":
            expected_phases.add("call")
        verify_keys(f"Execution phases for {nodeid}", expected_phases, received)
        outcome = (call or setup)["outcome"]
        if teardown["outcome"] != "PASSED":
            outcome = teardown["outcome"]
        records[nodeid] = {
            "criteria": criteria,
            "outcome": outcome,
            "call_ns": call["duration_ns"] if call else None,
        }
    return records


def aggregate(runs, configuration):
    for run in runs:
        verify_keys("Repeated feature selection", runs[0], run)
    tests = {}
    for nodeid, first in runs[0].items():
        records = [run[nodeid] for run in runs]
        if any(record["criteria"] != first["criteria"] for record in records):
            raise ValueError(f"Requirement mapping changed between rounds: {nodeid}")
        outcomes = sorted({record["outcome"] for record in records})
        if len(outcomes) != 1 or outcomes[0] in {"FAILED", "XPASS"}:
            raise ValueError(f"Invalid or inconsistent outcomes for {nodeid}: {outcomes}")
        tests[nodeid] = {
            "criteria": first["criteria"], "outcome": outcomes[0],
            "median_call_ns": median(record["call_ns"] for record in records) if outcomes[0] == "PASSED" else None,
        }
    if not any(record["outcome"] == "PASSED" for record in tests.values()):
        raise ValueError("No passing feature tests to time")
    criteria = defaultdict(set)
    for record in tests.values():
        for ref in record["criteria"]:
            criteria[criterion_id(ref)].add(record["outcome"])
    return {
        "schema": SCHEMA, "configuration": configuration, "rounds": len(runs),
        "outcomes": dict(Counter(record["outcome"] for record in tests.values())),
        "tests": tests, "criteria": {ref: sorted(outcomes) for ref, outcomes in sorted(criteria.items())},
    }


def comparable_configuration(report):
    config = dict(report["configuration"])
    # New optional fixtures are inactive on older lanes unless explicitly enabled.
    settings = config.pop("dependency_settings", {})
    return config, {name for name, enabled in settings.items() if enabled}


def grade(control, candidate, tolerance, floor_ns):
    if control["schema"] != candidate["schema"] or comparable_configuration(control) != comparable_configuration(candidate):
        raise ValueError("The baseline needs the same runner, suite, target, Python and dependency settings")
    if min(control["rounds"], candidate["rounds"]) < 3 or control["rounds"] != candidate["rounds"]:
        raise ValueError("Use the same number of rounds for both runs, with at least three")
    # Performance gates are report-only for now: compare the workloads both runs have, and name the rest
    # (see workload_changes) instead of rejecting the lane when tests are added, removed or renamed.
    shared = [nodeid for nodeid in control["tests"] if nodeid in candidate["tests"]]
    if not shared:
        # nothing was compared: that is not a pass (workload_changes names what differs)
        return ["not comparable: the baseline and this run have no workload in common"]
    failures = []
    for nodeid in shared:
        before = control["tests"][nodeid]
        after = candidate["tests"][nodeid]
        if before["criteria"] != after["criteria"]:
            failures.append(f"{nodeid}: requirement mapping changed")
        if before["outcome"] != after["outcome"]:
            failures.append(f"{nodeid}: {before['outcome']} became {after['outcome']}")
        if before["outcome"] != "PASSED" or after["outcome"] != "PASSED":
            continue
        previous_ms = before["median_call_ns"] / 1_000_000
        current_ms = after["median_call_ns"] / 1_000_000
        if after["median_call_ns"] > before["median_call_ns"] * (1 + tolerance) + floor_ns:
            failures.append(f"{nodeid}: median call time increased from {previous_ms:.3f} ms to {current_ms:.3f} ms")
    return failures


def workload_changes(control, candidate):
    """Workloads only the candidate has ("new, untimed": no reference yet) and only the reference has ("retired")."""
    added = sorted(set(candidate["tests"]) - set(control["tests"]))
    removed = sorted(set(control["tests"]) - set(candidate["tests"]))
    return added, removed


def provenance():
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    worktree = subprocess.check_output(["git", "status", "--porcelain"], cwd=REPO, text=True).splitlines()
    return {"revision": revision, "worktree": worktree, "python": platform.python_version(),
            "system": platform.platform(), "machine": platform.machine()}


def run(args, manifest):
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if any(out.iterdir()):
        raise ValueError(f"Use an empty results directory: {out}")
    inventory = validate(out, manifest)
    if args.baseline and not args.runner:
        raise ValueError("--baseline needs a stable --runner identifier")
    extra = strip_separator(args.pytest_args)
    if args.suite == "embedding" and not os.getenv("NEOC_EMBEDDING_BIN"):
        raise ValueError("The embedding lane requires the prebuilt Rust acceptance fixture")
    if args.suite == "neocloud-embedded":
        if sys.platform != "linux" or os.geteuid() == 0 or not os.getenv("NEOCLOUD_BIN"):
            raise ValueError("The embedded lane needs NEOCLOUD_BIN and a non-root Linux user")
        if any(option in {"docker", "--target=docker"} for option in extra):
            raise ValueError("The embedded lane uses --target local")
        if not any(option == "--target" or option.startswith("--target=") for option in extra):
            extra += ["--target", "local"]
    host = provenance()
    write(out / "provenance.json", {
        **host, "suite": args.suite, "pytest_args": extra, "runner": args.runner,
        "inputs": {key: os.getenv(key) for key in
                   ("NEOC_BIN", "NEOCLOUD_BIN", "NEOC_IMAGE", "NEOCLOUD_IMAGE", "NEOC_NATIVE_BUILDER_IMAGE", "SPEC_IMAGE_TAG",
                    "NEOCLOUD_EMBEDDED_IMAGE_ID", "NEOCLOUD_EMBEDDED_BINARY_SHA256", "NEOC_EMBEDDING_BIN")},
    })
    runs = []
    expected_selection = None
    failures = []
    changes = {"new_untimed": [], "retired": []}
    criteria = {ac["id"] for story in inventory["stories"].values() for ac in story["criteria"]}
    for number in range(1, args.rounds + 1):
        directory = out / f"round-{number:02d}"
        code, selection = pytest_run(directory, args.suite, extra)
        if code:
            failures.append(f"Round {number}: pytest exited {code}, see {directory / 'pytest.log'}")
        if not selection:
            failures.append(f"Round {number}: no selection receipt")
            continue
        if expected_selection is None:
            expected_selection = selection
        if selection != expected_selection:
            failures.append(f"Round {number}: selected tests, order, criteria or target changed")
        try:
            record = summarize(selection, directory)
            if {criterion_id(ref) for test in record.values() for ref in test["criteria"]} - criteria:
                raise ValueError("Selected a test outside the validated requirement inventory")
            runs.append(record)
        except ValueError as err:
            failures.append(f"Round {number}: {err}")
    if not failures:
        configuration = {
            "suite": args.suite, "target": expected_selection["target"], "runner": args.runner,
            "machine": host["machine"], "platform": sys.platform, "python": host["python"],
            "dependency_settings": {key: bool(os.getenv(key)) for key in
                                    ("NEOCLOUD_SPEC_VALKEY_URL", "NEOCLOUD_SPEC_KAFKA_BROKERS",
                                     "NEOCLOUD_SPEC_KAFKA_IMAGE", "NEOCLOUD_SPEC_COLD_EMBEDDED", "NEOC_EMBEDDING_BIN", "SPEC_SKIP_CARGO")},
        }
        try:
            report = aggregate(runs, configuration)
            write(out / "baseline.json", report)
            if args.baseline:
                control = read(args.baseline)
                failures.extend(grade(control, report, args.tolerance, args.noise_floor_ms * 1_000_000))
                added, removed = workload_changes(control, report)
                changes = {"new_untimed": added, "retired": removed}
                for nodeid in added:
                    print(f"new, untimed: {nodeid}")
                for nodeid in removed:
                    print(f"retired: {nodeid}")
            round_label = "round" if args.rounds == 1 else "rounds"
            outcomes = ", ".join(f"{count} {state}" for state, count in sorted(report["outcomes"].items()))
            print(f"Selected {len(report['criteria'])} criteria over {args.rounds} {round_label} ({outcomes})")
        except ValueError as err:
            failures.append(str(err))
    write(out / "gate.json", {"passed": not failures, "problems": failures, **changes})
    print(f"Feature benchmark records: {out}")
    for failure in failures:
        print(failure, file=sys.stderr)
    return int(bool(failures))


def strip_separator(args):
    return args[1:] if args[:1] == ["--"] else args


def graded_platform(out, case, manifest=None):
    """Grade a finished platform run. Its report must exist when a story's criterion names the comparison: a run that
    exits cleanly without one has not shown the criterion to hold. An ungated comparison (cron's only metric has no
    reference) is reported and never fails for being not comparable."""
    report = out / "samples/baseline.json"
    if not report.exists():
        if case in ratio_lanes.gated_comparisons(manifest):
            print(f"missing report for gated criterion: {case} produced no {report}", file=sys.stderr)
            return 1
        return 0
    return graded(out, "platform", ratio_lanes.platform_ratios(read(report)), manifest)


def graded(out, lane, ratios, manifest=None):
    """Grade a finished paired run against the criterion (ratio_gate) and keep the verdict beside its results."""
    result = ratio_lanes.grade(lane, ratios, manifest)
    write(out / "ratio.json", result)
    problems = ratio_lanes.ratio_gate.problems(result)
    for problem in problems:
        print(problem, file=sys.stderr)
    return int(bool(problems))


def compare(args, manifest):
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if any(out.iterdir()):
        raise ValueError(f"Use an empty results directory: {out}")
    case = manifest["comparisons"][args.case]
    write(out / "comparison.json", {"case": args.case, **case, "provenance": provenance()})
    if case["harness"] == "cli":
        from cli_cases import compare_cli
        args.rounds = args.rounds or 10
        code = compare_cli(args, out)
        summary = read(out / "summary.json")
        return code or graded(out, "cli", ratio_lanes.cli_ratios({"cases": {args.case: summary}}))
    if case["harness"] == "platform":
        if args.pytest_args:
            raise ValueError("Use platform/run.sh for platform baseline grading and suite options")
        env = {**os.environ, "FEATURE_SAMPLES": str(out / "samples")}
        operation = args.case.removeprefix("platform-")
        rounds = args.rounds or (3 if operation == "cron" else 10)
        command = ["bash", str(HERE / "platform/run.sh"), "--case", operation, "--rounds", str(rounds)]
        code = process(command, REPO, env, out / "benchmark.log")
        return code or graded_platform(out, args.case)
    env = {**os.environ, "BENCH_RESULTS": str(out / "samples")}
    if case["harness"] == "neighbors":
        if args.pytest_args:
            raise ValueError("Configure the neighbours benchmark with its NEIGHBOR_* environment variables")
        command = ["bash", str(OPENRESTY / "neighbors/run.sh")]
    else:
        env["BENCH_WORKLOAD"] = args.case
        command = ["bash", str(OPENRESTY / "run.sh"), *strip_separator(args.pytest_args)]
    return process(command, REPO, env, out / "benchmark.log")


def positive(value):
    number = int(value)
    if number < 1:
        raise argparse.ArgumentTypeError("use a positive integer")
    return number


def nonnegative(value):
    number = float(value)
    if not math.isfinite(number) or number < 0:
        raise argparse.ArgumentTypeError("use a finite non-negative number")
    return number


def main():
    manifest = read(FEATURES)
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    validate_command = commands.add_parser("validate", help="collect and validate both product inventories")
    validate_command.add_argument("--out", type=Path)
    run_command = commands.add_parser("run", help="time requirement tests and optionally grade a baseline")
    run_command.add_argument("--suite", choices=SUITES, required=True)
    run_command.add_argument("--out", type=Path, required=True)
    run_command.add_argument("--rounds", type=positive, default=3)
    run_command.add_argument("--runner")
    run_command.add_argument("--baseline", type=Path)
    run_command.add_argument("--tolerance", type=nonnegative, default=0.15)
    run_command.add_argument("--noise-floor-ms", type=nonnegative, default=5)
    run_command.add_argument("pytest_args", nargs=argparse.REMAINDER)
    compare_command = commands.add_parser("compare", help="run a matched NeoCloud/OpenResty or neoc/resty workload")
    compare_command.add_argument("--case", choices=manifest["comparisons"], required=True)
    compare_command.add_argument("--out", type=Path, required=True)
    compare_command.add_argument("--rounds", type=positive, help="paired CLI or platform trials (10, or 3 for cron)")
    compare_command.add_argument("--neoc-bin", default=os.getenv("NEOC_BIN", "neoc"))
    compare_command.add_argument("--resty-bin", default=os.getenv("RESTY_BIN", "resty"))
    compare_command.add_argument("pytest_args", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    try:
        if args.command == "run":
            return run(args, manifest)
        if args.command == "compare":
            return compare(args, manifest)
        if args.out:
            validate(args.out.resolve(), manifest)
        else:
            with tempfile.TemporaryDirectory(prefix="neoc-feature-collection-") as tmp:
                validate(Path(tmp), manifest)
        return 0
    except (KeyError, OSError, ValueError) as err:
        print(f"Feature benchmark: {err}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
