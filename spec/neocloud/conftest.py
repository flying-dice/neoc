"""Fixtures for the NeoCloud part of the suite (black box: the binary, its HTTP surface and its command line).

* `neocloud_bin`  - the binary under test: NEOCLOUD_BIN, else `cargo build -p neocloud` (console build skipped).
                    With `--target docker`: a script that runs the neocloud image, and every node below is a container
                    of a Compose stack of its own (neocloud/dockernode.py, harness/stack.py).
* `node`          - one scratch node (embedded Postgres, open API, node name `spec-a`) shared by the whole session.
                    Tests use unique app names (`node.unique()`), so they do not disturb each other.
* `node_b`        - a second node on `node`'s database (a cluster of two).
* `auth_node`     - a node that requires an API token (`auth_node.token`).
* `limits_node`   - small budgets (1 s call, 16 MiB heap, 1 VM per app, 4 s idle eviction, app domain `spec.test`).
* `native_node`   - a node whose LUA_CPATH names the native fixture module (built once from crates/neoc-module).
* `source_node`   - a node that polls releases every 10 s, plus `hosts` (fake GitHub-shaped and GitLab-shaped hosts).
* `fresh_node`    - a function-scoped node of its own (restarts, flags, signals).

Tests are marked `@pytest.mark.story("neocloud", "<id>", ac=<n>)`. Console stories test the API behind each screen;
UI behaviour itself is covered by Storybook in crates/neocloud/console, not here.
"""
import shutil
import subprocess
import sys

import pytest

from harness import dockerrun, target
from harness import native as native_mod
from neocloud import helpers
from neocloud.helpers import FakeHosts, Node


def pytest_collection_modifyitems(items):
    for item in items:
        if "neocloud" in item.nodeid.split("::")[0].replace("\\", "/").split("/"):
            item.add_marker(pytest.mark.neocloud)


@pytest.fixture(scope="session")
def neocloud_bin(tmp_path_factory):
    if sys.platform.startswith("win"):
        pytest.skip("the NeoCloud suite assumes a POSIX system")
    if target.is_docker():
        return dockerrun.write_wrapper(tmp_path_factory.mktemp("neocloud-bin") / "neocloud", target.image("neocloud"),
                                       target.basetemp(), home="/tmp")
    return helpers.build_neocloud()


@pytest.fixture(scope="session")
def scratch(tmp_path_factory):
    return tmp_path_factory.mktemp("neocloud")


def _node(neocloud_bin, scratch, name, **kw):
    n = Node(neocloud_bin, scratch, name, **kw)
    try:
        n.start()
    except Exception as exc:  # a node that cannot start is a failure of the product, not of the test
        pytest.fail(str(exc))
    return n


@pytest.fixture(scope="session")
def node(neocloud_bin, scratch):
    n = _node(neocloud_bin, scratch, "spec-a")
    yield n
    n.dispose()


@pytest.fixture(scope="session")
def node_b(neocloud_bin, scratch, node):
    n = _node(neocloud_bin, scratch, "spec-b", database_url=node.database())
    yield n
    n.dispose()


@pytest.fixture(scope="session")
def auth_node(neocloud_bin, scratch):
    n = _node(neocloud_bin, scratch, "spec-auth", token="spec-secret-token")
    yield n
    n.dispose()


@pytest.fixture(scope="session")
def limits_node(neocloud_bin, scratch):
    n = _node(neocloud_bin, scratch, "spec-limits",
              args=["--call-budget-ms", "1000", "--vm-memory-mb", "16", "--pool-size", "1", "--idle-evict-secs", "4",
                    "--poll-secs", "1", "--app-domain", "spec.test"])
    yield n
    n.dispose()


@pytest.fixture
def fresh_node(neocloud_bin, tmp_path):
    made = []

    def make(name="spec-fresh", **kw):
        n = Node(neocloud_bin, tmp_path, name, **kw)
        made.append(n)
        n.start()
        return n

    yield make
    for n in made:
        n.dispose()


@pytest.fixture(scope="session")
def native_lib(tmp_path_factory):
    if not native_mod.supported():
        pytest.skip("dynamic native modules are supported on Linux and macOS only (vault decision 009)")
    root = tmp_path_factory.mktemp("neocloud-native")
    libs = native_mod.NativeLibs(root)
    libs.build("good", None)
    d = root / "modules"
    d.mkdir()
    shutil.copy(str(libs.good), str(d / ("hello_native." + native_mod.ext())))
    (d / "hello_native.json").write_text('{"summary": "Greets people, natively"}')
    (d / ("broken." + native_mod.ext())).write_text("this is not a shared library")
    return d


@pytest.fixture(scope="session")
def native_node(neocloud_bin, scratch, native_lib):
    template = str(native_lib / ("?." + native_mod.ext()))
    n = _node(neocloud_bin, scratch, "spec-native", env={"LUA_CPATH": template})
    yield n
    n.dispose()


@pytest.fixture
def hosts():
    h = FakeHosts()
    yield h
    h.close()


@pytest.fixture(scope="session")
def source_node(neocloud_bin, scratch):
    n = _node(neocloud_bin, scratch, "spec-source", args=["--source-poll-secs", "10"])
    yield n
    n.dispose()


CRON_APP = '''
local http = require("neocloud:http")
local cron = require("neocloud:cron")
local sql = require("neocloud:sql")
local node = require("neocloud:node")
sql.exec("CREATE TABLE IF NOT EXISTS runs (expr text, at text, node text)")
cron.on_schedule(function(expression, scheduled_time)
  sql.exec("INSERT INTO runs VALUES ($1, $2, $3)", { expression, tostring(scheduled_time), node.name() })
  error("cron boom")
end)
http.on_request(function() return "up" end)
'''


class CronRun:
    def __init__(self, app, rows):
        self.app, self.rows = app, rows


@pytest.fixture(scope="session")
def cron_run(node, node_b):
    """An app with a `* * * * *` schedule loaded on both nodes, waited on until one occurrence has run (up to a minute)."""
    app = node.unique("cron")
    r = node.deploy(app, {"main.luau": CRON_APP}, apis=["neocloud:http", "neocloud:cron", "neocloud:sql", "neocloud:node"],
                    crons=["* * * * *"])
    assert r.status == 201, r
    for n in (node, node_b):
        assert helpers.until(lambda: n.app(app).status == 200, 20), "the cron app did not load on %s" % n.name

    def rows():
        data = node.post("/api/apps/%s/sql" % app, {"sql": "select expr, at, node from runs order by at"}).data
        return data.get("rows") if isinstance(data, dict) else None

    assert helpers.until(rows, 100, 1.0), "no cron occurrence ran within 100 s"
    import time
    time.sleep(4)  # a second claimant would have run by now
    return CronRun(app, rows())
