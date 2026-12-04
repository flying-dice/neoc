"""Pytest adapter for the existing black-box acceptance suite."""
from __future__ import annotations

import json
import os
from pathlib import Path

import pytest


def pytest_configure(config):
    config.feature_receipts = Path(os.environ["NEOC_FEATURE_RECEIPTS"])
    (config.feature_receipts / "receipts.jsonl").touch()


@pytest.hookimpl(trylast=True)
def pytest_collection_finish(session):
    from harness.traceability import refs

    target = session.config.getoption("--target")
    selection = {
        "target": target,
        "items": [
            {"nodeid": item.nodeid, "criteria": [list(ref) for ref in sorted(set(refs(item)))]}
            for item in session.items
        ],
    }
    path = session.config.feature_receipts / "selection.json"
    path.write_text(json.dumps(selection, indent=2) + "\n", encoding="utf-8")


def pytest_runtest_logreport(report):
    destination = Path(os.environ["NEOC_FEATURE_RECEIPTS"]) / "receipts.jsonl"
    outcome = report.outcome.upper()
    if hasattr(report, "wasxfail"):
        outcome = "XFAIL" if report.skipped else "XPASS"
    failure = None
    if report.longrepr is not None and report.longreprtext:
        failure = report.longreprtext.rstrip().split("\n")[-1]
        if "[XPASS(strict)]" in report.longreprtext:
            outcome = "XPASS"
    row = {
        "nodeid": report.nodeid,
        "phase": report.when,
        "outcome": outcome,
        "duration_ns": round(report.duration * 1_000_000_000),
        "reason": failure,
    }
    encoded = json.dumps(row)
    if token := os.getenv("GITHUB_TOKEN"):
        encoded = encoded.replace(token, "[redacted]")
    with destination.open("a", encoding="utf-8") as output:
        output.write(encoded + "\n")
