"""Story 033: Keep an app within limits."""
import concurrent.futures
import subprocess
import time

import pytest

from harness import target
from neocloud.helpers import HTTP, clean_env, echo_app, routed, until

STORY = "033"
HOG = routed('''
  if req.path == "/spin" then while true do end end
  if req.path == "/memory" then
    local t = {}
    for i = 1, 1e8 do t[i] = string.rep("x", 1024) .. i end
    return "allocated"
  end
  if req.path == "/ok" then return "fine" end
  if req.path == "/size" then return tostring(#req:text()) end''', 'local _ = 0')


@pytest.fixture(scope="module")
def hog(limits_node):
    name = limits_node.unique("hog")
    assert limits_node.deploy(name, {"main.luau": HOG}, apis=HTTP).status == 201
    return name


@pytest.mark.story("neocloud", STORY, ac=1)
def test_a_call_over_the_time_budget_is_stopped_and_answered_with_an_error(limits_node, hog):
    """A call over the time budget (10 seconds by default; here 1) is stopped and answered with an error."""
    began = time.time()
    r = limits_node.app(hog, "/spin")
    took = time.time() - began
    assert r.status == 500 and "time budget exceeded" in r.error, r
    assert 0.8 <= took <= 6, took
    assert limits_node.app(hog, "/ok").text == "fine", "the app keeps serving"


@pytest.mark.story("neocloud", STORY, ac=1)
def test_the_default_call_budget_is_ten_seconds(node):
    """A call over the time budget (10 seconds by default ...)."""
    assert node.get("/api/platform").data["limits"]["call_budget_ms"] == 10000


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_vm_over_its_heap_budget_is_stopped_without_affecting_other_apps(limits_node, hog):
    """A VM over its heap budget (64 MiB by default; here 16) is stopped without affecting other apps."""
    other = limits_node.unique("neighbour")
    limits_node.deploy(other, {"main.luau": echo_app("neighbour")}, apis=HTTP)
    with concurrent.futures.ThreadPoolExecutor(2) as ex:
        bad = ex.submit(lambda: limits_node.app(hog, "/memory"))
        time.sleep(0.2)
        assert limits_node.app(other).text == "neighbour"
        r = bad.result(60)
    assert r.status == 500 and "memory" in r.error.lower(), r
    assert limits_node.app(hog, "/ok").text == "fine"
    assert limits_node.app(other).text == "neighbour"


@pytest.mark.story("neocloud", STORY, ac=2)
def test_the_default_heap_is_64_mib(node):
    """(the default heap budget)"""
    assert node.get("/api/platform").data["limits"]["vm_memory_mb"] == 64


@pytest.mark.story("neocloud", STORY, ac=3)
def test_at_most_two_vms_per_app_per_node_by_default(node, limits_node, hog):
    """At most 2 VMs per app per node by default."""
    assert node.get("/api/platform").data["limits"]["pool_size"] == 2
    app = node.unique("pool")
    node.deploy(app, {"main.luau": echo_app("p")}, apis=HTTP)
    with concurrent.futures.ThreadPoolExecutor(8) as ex:
        assert all(r.status == 200 for r in ex.map(lambda _: node.app(app), range(24)))
    vms = until(lambda: node.get("/api/cluster").data["nodes"][0]["loaded"].get(app, {}).get("vms"), 15, 0.5)
    assert vms and vms <= 2, vms
    assert limits_node.get("/api/platform").data["limits"]["pool_size"] == 1


@pytest.mark.story("neocloud", STORY, ac=4)
def test_limits_are_settable_by_flag_or_environment_variable(fresh_node):
    """Limits are settable by flag or environment variable (and keep their floors: call budget at least 100 ms, heap 8 MiB
    to 4 GiB, 1 to 32 VMs)."""
    n = fresh_node("spec-limitflags", args=["--call-budget-ms", "2500", "--pool-size", "3"], env={"NEOCLOUD_VM_MEMORY_MB": "32"})
    assert n.get("/api/platform").data["limits"] == {"call_budget_ms": 2500, "vm_memory_mb": 32, "pool_size": 3, "idle_evict_secs": 120,
                                                    "bundle_bytes": 8 * 1024 * 1024}


@pytest.mark.story("neocloud", STORY, ac=4)
@pytest.mark.parametrize("flag,value", [("--call-budget-ms", "99"), ("--vm-memory-mb", "7"), ("--vm-memory-mb", "4097"),
                                        ("--pool-size", "0"), ("--pool-size", "33")])
def test_a_limit_outside_its_range_is_refused_at_start(neocloud_bin, tmp_path, flag, value):
    """...the call budget has a floor of 100 ms, the heap runs from 8 MiB to 4 GiB, VMs per app 1 to 32."""
    r = subprocess.run([str(neocloud_bin), "serve", "--listen", "127.0.0.1:0", "--data-dir", str(tmp_path), flag, value],
                       stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True, env=clean_env(), timeout=30)
    assert r.returncode != 0 and flag in r.stderr, r.stderr


@pytest.mark.story("neocloud", STORY, ac=5)
def test_a_request_body_over_8_mib_is_refused_with_413(node, hog):
    """A request body over 8 MiB is refused with 413."""
    app = node.unique("body")
    node.deploy(app, {"main.luau": HOG}, apis=HTTP)
    big = node.app(app, "/size", method="POST", data=b"a" * (9 * 1024 * 1024))
    assert big.status == 413, big
    ok = node.app(app, "/size", method="POST", data=b"a" * (7 * 1024 * 1024))
    assert ok.status == 200 and ok.text == str(7 * 1024 * 1024)


@pytest.mark.story("neocloud", STORY, ac=5)
def test_one_revisions_files_over_8_mib_are_refused_at_deploy(node):
    """...one revision's Luau and `public/` files over 8 MiB are refused at deploy."""
    r = node.deploy(node.unique("heavy"), {"main.luau": echo_app(), "public/a.txt": "a" * (5 * 1024 * 1024), "public/b.txt": "b" * (4 * 1024 * 1024)})
    assert r.status == 400 and "the bundle exceeds 8 MiB" in r.error, r


@pytest.mark.story("neocloud", STORY, ac=7)
@pytest.mark.parametrize("limit", [1, 3])
def test_http_concurrency_bounds_suspended_handlers_in_one_vm(limits_node, limit):
    app = limits_node.unique("overlap")
    source = routed("""
        active += 1
        peak = math.max(peak, active)
        task.wait(0.05)
        active -= 1
        return { path = req.path, peak = peak }
    """, 'local task = require("std:task"); local active, peak = 0, 0')
    assert limits_node.deploy(app, {"main.luau": source}, apis=HTTP + ["std:task"],
                              http_concurrency=limit).status == 201
    with concurrent.futures.ThreadPoolExecutor(9) as ex:
        replies = list(ex.map(lambda i: limits_node.app(app, "/req%d" % i), range(9)))
    assert [r.data["path"] for r in replies] == ["/req%d" % i for i in range(9)]
    assert max(r.data["peak"] for r in replies) == limit


@pytest.mark.story("neocloud", STORY, ac=7)
def test_an_overlapping_request_keeps_its_own_deadline(limits_node):
    app = limits_node.unique("overlap-budget")
    source = routed("""
        if req.path == "/loop" then looping = true; while true do end end
        if req.path == "/probe" then return tostring(looping) end
        task.wait(0.75)
        return req.path
    """, 'local task = require("std:task"); local looping = false')
    assert limits_node.deploy(app, {"main.luau": source}, apis=HTTP + ["std:task"],
                              http_concurrency=3).status == 201
    with concurrent.futures.ThreadPoolExecutor() as ex:
        loop = ex.submit(limits_node.app, app, "/loop")
        assert until(lambda: limits_node.app(app, "/probe").text == "true", 3, 0.02)
        assert not loop.done()
        time.sleep(0.4)
        survivor = ex.submit(limits_node.app, app, "/survivor")
        assert "time budget exceeded" in loop.result(3).error
        assert survivor.result(3).text == "/survivor"


@pytest.mark.story("neocloud", STORY, ac=6)
def test_cpu_bound_handler_yields_to_a_neighbour_and_keeps_its_admission_slot(fresh_node):
    """A CPU-bound handler gives its host worker to another app while retaining its slot and deadline. Script-owned
    coroutines preserve their original yielded and returned values."""
    n = fresh_node("spec-cooperative", args=["--call-budget-ms", "2500", "--pool-size", "1"],
                   env={"TOKIO_WORKER_THREADS": "1"})
    busy = n.unique("cooperative")
    neighbour = n.unique("neighbour")
    source = routed("""
        if req.path == "/busy" then
            sql.exec("INSERT INTO started VALUES (true)")
            while true do end
        end
        local child = coroutine.create(function()
            coroutine.yield("pause")
            return "finished"
        end)
        local first_ok, first = coroutine.resume(child)
        local second_ok, second = coroutine.resume(child)
        assert(first_ok and second_ok)
        return first .. ":" .. second
    """, '''
        local sql = require("neocloud:sql")
        sql.exec("CREATE TABLE IF NOT EXISTS started (running bool)")
    ''')
    assert n.deploy(busy, {"main.luau": source}, apis=HTTP + ["neocloud:sql"], http_concurrency=1).status == 201
    assert n.deploy(neighbour, {"main.luau": echo_app("neighbour")}, apis=HTTP).status == 201
    assert n.app(neighbour).text == "neighbour"
    assert n.app(busy).text == "pause:finished"
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        began = time.monotonic()
        active = pool.submit(n.app, busy, "/busy")
        observations = []

        def handler_started():
            if target.is_docker():
                # Read the committed marker out of band. The neighbouring app
                # request below is the probe of the single HTTP worker.
                schema = "nc_app_" + busy.replace("-", "_")
                count = n.stack.psql(f'SELECT count(*) FROM "{schema}".started')
                observations.append(count)
                return count == "1"
            reply = n.post(f"/api/apps/{busy}/sql", {"sql": "SELECT count(*)::int AS count FROM started", "rows": True})
            observations.append((reply.status, reply.data))
            return reply.status == 200 and reply.data["rows"] == [{"count": 1}]

        assert until(handler_started, timeout=5, every=0.02), (observations[-3:], active.result(timeout=5))
        assert not active.done(), "the CPU-bound request ended before the neighbouring request could be tested"
        waiting = pool.submit(n.app, busy)
        for _ in range(3):
            assert n.app(neighbour).text == "neighbour"
            assert not active.done()
            assert not waiting.done(), "the busy route released its admission slot"
            time.sleep(0.05)
        exhausted = active.result(timeout=7)
        assert exhausted.status == 500 and "time budget exceeded" in exhausted.error, exhausted
        assert 2.1 <= time.monotonic() - began <= 5
        assert waiting.result(timeout=7).text == "pause:finished"
