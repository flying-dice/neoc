"""Traceability between tests and the requirements vault.

Every test carries `@pytest.mark.story("<project>", "<story id>", ac=<n or (n, m)>)`:

* collection fails when a test has no story marker, names a story file that is not in the vault
  (`crates/<project>/requirements/stories/<id>-*.md`), or an acceptance criterion the story does not have;
* `pytest --spec-report` prints, per story and acceptance criterion, the tests that encode it and how they ended
  (PASS, FAIL, XFAIL = vault says not met, XPASS! = now met: update the vault and remove the xfail, SKIP).
"""
from __future__ import annotations

import re
from collections import OrderedDict, defaultdict
from pathlib import Path
from typing import Dict, List, Optional, Tuple

import pytest

REPO = Path(__file__).resolve().parents[2]


def vault(project: str) -> Path:
    return REPO / "crates" / project / "requirements"


class Story:
    def __init__(self, project: str, sid: str, path: Path) -> None:
        self.project, self.sid, self.path = project, sid, path
        text = path.read_text(encoding="utf-8")
        title = re.search(r"^# (.+)$", text, re.M)
        self.title = title.group(1).strip() if title else path.stem
        self.criteria = self._criteria(text)
        status = re.search(r"^\*\*Status today:\*\*\s*(.+)$", text, re.M)
        self.status = status.group(1).strip() if status else ""

    @staticmethod
    def _criteria(text: str) -> List[str]:
        match = re.search(r"^## Acceptance criteria\s*\n(.*?)(?=^\*\*Status today|^## |\Z)", text, re.M | re.S)
        if not match:
            return []
        items: List[str] = []
        for line in match.group(1).splitlines():
            item = re.match(r"^(?:- |\d+\. )(.+)", line)
            if item:
                items.append(item.group(1).strip())
            elif line.startswith("  ") and items and line.strip():
                items[-1] += " " + line.strip()
        return items


_stories: Dict[Tuple[str, str], Optional[Story]] = {}


def story(project: str, sid: str) -> Optional[Story]:
    key = (project, sid)
    if key not in _stories:
        found = sorted((vault(project) / "stories").glob("%s-*.md" % sid))
        _stories[key] = Story(project, sid, found[0]) if found else None
    return _stories[key]


def all_stories(project: str) -> List[Story]:
    out = []
    for path in sorted((vault(project) / "stories").glob("[0-9][0-9][0-9]-*.md")):
        s = story(project, path.name[:3])
        if s:
            out.append(s)
    return out


def refs(item) -> List[Tuple[str, str, int]]:
    """(project, story id, ac) for every story marker of a test (a test may encode several criteria)."""
    out: List[Tuple[str, str, int]] = []
    for mark in item.iter_markers("story"):
        if len(mark.args) != 2:
            raise ValueError("story marker needs (project, story id)")
        project, sid = mark.args
        acs = mark.kwargs.get("ac")
        if acs is None:
            raise ValueError("story marker needs ac=<criterion number>")
        for ac in (acs if isinstance(acs, (tuple, list)) else (acs,)):
            out.append((project, str(sid), int(ac)))
    return out


def pytest_addoption(parser):
    parser.addoption("--spec-report", action="store_true", default=False,
                     help="print which acceptance criteria of the vault have tests, and how those ended")


def pytest_collection_modifyitems(session, config, items):
    problems: List[str] = []
    for item in items:
        if item.get_closest_marker("story") is None:
            problems.append("%s: no @pytest.mark.story(...) marker" % item.nodeid)
            continue
        try:
            found = refs(item)
        except ValueError as exc:
            problems.append("%s: %s" % (item.nodeid, exc))
            continue
        for project, sid, ac in found:
            st = story(project, sid)
            if st is None:
                problems.append("%s: no story %s-*.md in crates/%s/requirements/stories" % (item.nodeid, sid, project))
            elif not 1 <= ac <= len(st.criteria):
                problems.append("%s: story %s (%s) has %d acceptance criteria, not %d" % (
                    item.nodeid, sid, st.title, len(st.criteria), ac))
    if problems:
        raise pytest.UsageError("traceability check failed:\n  " + "\n  ".join(problems))
    config._spec_items = list(items)  # type: ignore[attr-defined]


_outcomes: Dict[str, str] = {}


def pytest_runtest_logreport(report):
    if report.when == "call" or (report.when == "setup" and (report.failed or report.skipped)):
        if hasattr(report, "wasxfail"):
            state = "XFAIL" if report.skipped else "XPASS"
        elif report.failed:
            text = str(report.longrepr)
            state = "XPASS!" if "XPASS(strict)" in text else "FAIL"
        elif report.skipped:
            state = "SKIP"
        else:
            state = "PASS"
        _outcomes[report.nodeid] = state
    elif report.when == "teardown" and report.failed:
        _outcomes[report.nodeid] = "FAIL"


def pytest_terminal_summary(terminalreporter, exitstatus, config):
    if not config.getoption("--spec-report"):
        return
    items = getattr(config, "_spec_items", [])
    by_ac: Dict[Tuple[str, str, int], List[Tuple[str, str]]] = defaultdict(list)
    projects = OrderedDict()
    for item in items:
        for project, sid, ac in refs(item):
            by_ac[(project, sid, ac)].append((item.nodeid.split("::", 1)[-1], _outcomes.get(item.nodeid, "NOT RUN")))
            projects[project] = True
    tr = terminalreporter
    tr.section("spec report: acceptance criteria and the tests that encode them")
    totals: Dict[str, int] = defaultdict(int)
    for project in projects:
        tr.write_line("")
        tr.write_line("== %s ==" % project)
        for st in all_stories(project):
            counts: Dict[str, int] = defaultdict(int)
            lines: List[str] = []
            for n, text in enumerate(st.criteria, 1):
                tests = by_ac.get((project, st.sid, n), [])
                if not tests:
                    lines.append("    AC%-2d NO TEST  %s" % (n, _short(text)))
                    counts["NO TEST"] += 1
                    totals["NO TEST"] += 1
                    continue
                states = [s for _, s in tests]
                lines.append("    AC%-2d %-8s %s" % (n, _worst(states), _short(text)))
                for name, state in tests:
                    lines.append("           - %s [%s]" % (name, state))
                    counts[state] += 1
                    totals[state] += 1
            summary = ", ".join("%d %s" % (v, k) for k, v in sorted(counts.items()))
            tr.write_line("  %s %s (%s)" % (st.sid, st.title, summary or "no tests"))
            for line in lines:
                tr.write_line(line)
    tr.write_line("")
    tr.write_line("totals by test x criterion: " + ", ".join("%d %s" % (v, k) for k, v in sorted(totals.items())))


_ORDER = ["FAIL", "XPASS!", "NOT RUN", "XFAIL", "SKIP", "PASS", "XPASS"]


def _worst(states: List[str]) -> str:
    for s in _ORDER:
        if s in states:
            return s
    return states[0]


def _short(text: str, n: int = 90) -> str:
    text = re.sub(r"[`*]", "", text)
    return text if len(text) <= n else text[: n - 1] + "…"
