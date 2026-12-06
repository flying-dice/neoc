"""examples/neocloud-demo on a node, as its README says: bundled with neoc (the Luau library text_utils pulled in
through LUA_PATH), deployed with its declared modules granted, and served with fast_hash, a native library the operator
installed on the node's LUA_CPATH. The neoc side of the examples is spec/neoc/test_examples.py."""
import json
import shutil

import pytest

from harness import native as native_mod


@pytest.mark.story("neocloud", "014", ac=(1, 3))
@pytest.mark.native
def test_neocloud_demo_serves_with_its_luau_library_bundled_and_the_native_one_from_the_node(sandbox, example_libs, fresh_node):
    """A library whose file name matches a template in the node's `LUA_CPATH` is offered as a native module after the
    node starts; a native module is granted and declared like any other module."""
    demo = sandbox.work / "examples"
    shutil.copytree(str(native_mod.EXAMPLES), str(demo), ignore=shutil.ignore_patterns("target"))
    bundle = sandbox.root / "neocloud-demo.luau"
    res = sandbox.neoc("bundle", "main.luau", "-o", bundle, cwd=demo / "neocloud-demo", env={"LUA_PATH": "../text_utils/?.luau;;"})
    assert res.returncode == 0, res

    modules = sandbox.root / "modules"  # how an operator installs a native module: a folder on the node's LUA_CPATH
    modules.mkdir()
    shutil.copy(str(example_libs["fast_hash"]), str(modules / ("fast_hash." + native_mod.ext())))
    node = fresh_node("spec-demo", native_modules=modules)
    assert "fast_hash" in node.get("/api/platform").data["modules"]["native"]

    manifest = json.loads((demo / "neocloud-demo" / "neocloud.json").read_text())
    app = node.unique("demo")
    r = node.deploy(app, {"main.luau": bundle.read_text(encoding="utf-8")}, apis=manifest["apis"])
    assert r.status == 201 and not r.data.get("pending"), r
    answer = node.wait_app(app, lambda r: r.status == 200, path="/?title=H%C3%A9llo%2C%20W%C3%B6rld!%20and%20more")
    assert answer is not None
    body = answer.data
    assert body["slug"] == "hello-world-and-more" and body["words"] == 4 and body["short"] == "Héllo, …", body
    assert 1 <= body["shard"] <= 8 and len(body["hash"]) == 16, body
    hello = node.app(app, "/?title=hello").data
    assert hello["hash"] == "9555e8555c62dcfd", hello  # what neoc computes for the same text
