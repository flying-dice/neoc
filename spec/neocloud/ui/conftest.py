"""Fixtures for the console's GUI tests (pytest-playwright, Chromium).

The nodes are the NeoCloud part's own (`node` is overridden below by one of the GUI part's own; `node_b`, `auth_node`, `source_node`, `native_node`, `fresh_node`, `hosts`
from ../conftest.py); this file adds the browser side:

* `console_dist` - the console is built (`bun run build` in crates/neocloud/console) when its sources are newer than
                   `dist/`. A debug binary serves `console/dist` from disk, so no relink is needed; with `NEOCLOUD_BIN` set the
                   binary is taken as it is, console and all.
* `ui`           - a `Console` for one page: `ui.goto("#/p/<app>/code")`, `ui.t("<data-testid>")`.
* `ui_for(node)` - the same for another node (an auth node, a fresh node).

Everything in the page is found by `data-testid` (see crates/neocloud/console/README.md); text is only ever *asserted*.
Run headed with `--headed`, slowly with `--slowmo 300`.
"""
from __future__ import annotations

import os
import subprocess
from pathlib import Path
from typing import Any, Callable, Optional

import pytest
from playwright.sync_api import Locator, Page, expect

import json

from harness import target
from neocloud.helpers import CRATE, HTTP, FakeHosts, Node, echo_app, make_targz

CONSOLE = CRATE / "console"
WAIT_MS = 20_000

expect.set_options(timeout=WAIT_MS)


def _newest(path: Path) -> float:
    return max((p.stat().st_mtime for p in path.rglob("*") if p.is_file()), default=0.0)


@pytest.fixture(scope="session")
def console_dist() -> Path:
    dist = CONSOLE / "dist"
    if os.environ.get("NEOCLOUD_BIN") or target.is_docker():  # the binary (or the image) carries its console
        return dist
    stale = not (dist / "index.html").exists() or _newest(CONSOLE / "src") > (dist / "index.html").stat().st_mtime
    if stale:
        subprocess.run(["bun", "run", "build"], cwd=str(CONSOLE), check=True)
    return dist


@pytest.fixture(scope="session")
def node(neocloud_bin, scratch):
    """The GUI part's own node (overrides the API part's session `node` for everything under ui/): the screens list and
    count apps, so what the API part deployed must never show up here, and the other way round."""
    n = Node(neocloud_bin, scratch, "spec-ui")
    try:
        n.start()
    except Exception as exc:  # a node that cannot start is a failure of the product, not of the test
        pytest.fail(str(exc))
    yield n
    n.dispose()


@pytest.fixture(scope="session")
def node_b(neocloud_bin, scratch, node):
    """The GUI part's second node, on the GUI part's own `node`'s database (the API part's `node_b` joins the API part's
    `node`: the two must not be shared, whichever part runs first)."""
    n = Node(neocloud_bin, scratch, "spec-ui-b", database_url=node.database())
    try:
        n.start()
    except Exception as exc:
        pytest.fail(str(exc))
    yield n
    n.dispose()


@pytest.fixture(scope="session")
def browser_context_args(browser_context_args: dict) -> dict:
    return dict(browser_context_args, viewport={"width": 1440, "height": 1000}, locale="en-GB", timezone_id="UTC")


class Console:
    """One browser page on one node's console."""

    def __init__(self, page: Page, node: Node) -> None:
        self.page, self.node = page, node
        page.set_default_timeout(WAIT_MS)

    def t(self, testid: str) -> Locator:
        return self.page.get_by_test_id(testid)

    def goto(self, route: str = "#/") -> "Console":
        """Open the console at a hash route (`#/`, `#/cluster`, `#/adapters`, `#/p/<app>[/<section>]`)."""
        self.page.goto("%s/console/%s" % (self.node.url, route))
        expect(self.t("console-shell-main")).to_be_visible()
        return self

    def open_app(self, app: str, section: str = "") -> "Console":
        return self.goto("#/p/%s%s" % (app, "/" + section if section else ""))

    def reopen(self) -> "Console":
        self.page.reload()
        expect(self.t("console-shell-main")).to_be_visible()
        return self

    def api(self, path: str) -> Any:
        return self.node.get(path).data


def slug(text: str) -> str:
    """The console's `slug()` (src/lib/testid.ts): the stable part of an id made from an identifier."""
    out, last = [], True
    for ch in text.lower():
        if ch.isalnum() and ch.isascii():
            out.append(ch)
            last = False
        elif not last:
            out.append("-")
            last = True
    return "".join(out).strip("-")


@pytest.fixture
def ui(page: Page, node: Node, console_dist: Path) -> Console:
    return Console(page, node)


@pytest.fixture
def ui_for(page: Page, console_dist: Path) -> Callable[[Node], Console]:
    return lambda n: Console(page, n)


@pytest.fixture
def ui_hosts():
    """A fake GitHub-shaped release host of the test's own (tags like v1.0.0 repeat from test to test, so each test starts
    with an empty repository, and publishing never changes what the API tests see)."""
    h = FakeHosts()
    yield h
    h.close()


class Catalog:
    """Apps installed from releases on a fake host: `publish` a release for an app, `add` the app to the catalog."""

    def __init__(self, node: Node, hosts: FakeHosts) -> None:
        self.node, self.hosts = node, hosts

    def source(self, app: str, **extra: Any) -> dict:
        body = {"kind": "github", "url": self.hosts.gh_origin, "token": self.hosts.GH_TOKEN, "location": "acme/apps",
                "asset": "%s-*.tar.gz" % app, "auto_deploy": True}
        body.update(extra)
        return body

    def publish(self, app: str, tag: str, apis: Optional[list] = None, prerelease: bool = False) -> str:
        """A release `tag` carrying this app's archive (an app answering with its tag). Returns the asset's name."""
        manifest = {"name": app, "version": tag.lstrip("v"), "description": "console test app", "apis": HTTP if apis is None else apis}
        archive = make_targz({"neocloud.json": json.dumps(manifest), "main.luau": echo_app(tag)})
        name = "%s-%s.tar.gz" % (app, tag)
        self.hosts.publish(tag, {name: archive}, prerelease=prerelease)
        return name

    def add(self, app: str, **extra: Any):
        return self.node.put("/api/apps/%s/source" % app, self.source(app, **extra))

    def sync(self, app: str):
        return self.node.post("/api/apps/%s/source/sync" % app)

    def view(self, app: str) -> dict:
        return self.node.get("/api/apps/%s/source" % app).data


@pytest.fixture
def catalog(source_node: Node, ui_hosts: FakeHosts) -> Catalog:
    return Catalog(source_node, ui_hosts)


@pytest.fixture
def ui_source(page: Page, source_node: Node, console_dist: Path) -> Console:
    """The console of the node that follows releases."""
    return Console(page, source_node)
