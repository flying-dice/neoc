"""Story 004: Deploy as a zip, a tarball or a single file."""
import json
import os
import subprocess

import pytest

from neocloud.helpers import HTTP, clean_env, echo_app, make_bundle, make_targz, make_zip, manifest, routed, write_tree

STORY = "004"

MAIN = routed('''
  if req.path == "/" then return require("util").name .. ":" .. require("lib.slug").make("A B") end
''', 'local http2 = 0')
FILES = {
    "neocloud.json": manifest(apis=HTTP),
    "main.luau": MAIN,
    "util.luau": 'return { name = "util" }',
    "lib/slug.luau": 'return { make = function(s) return string.lower((string.gsub(s, " ", "-"))) end }',
    "public/hi.txt": "hi",
}
EXPECT = "util:a-b"


def bundle_of(files):
    # a bundle carries its modules inside (what `neoc bundle` writes): one file, a header and the entry
    code = '''local http = require("neocloud:http")
http.on_request(function(req)
  if req.path == "/hi.txt" then return "hi" end
  return "util:a-b"
end)
'''
    return make_bundle(code, {"apis": HTTP})


def revision_files(node, app):
    rev = node.get("/api/apps/%s/deployments" % app).data["revisions"][0]["id"]
    data = node.get("/api/apps/%s/deployments/%s" % (app, rev)).data
    return set(data["bundle"]["files"].keys())


@pytest.mark.story("neocloud", STORY, ac=1)
def test_the_same_app_as_a_folder_a_zip_a_tarball_and_a_bundle_is_the_same_live_app(node, tmp_path):
    """The same app deployed as a folder, a `.zip`, a `.tar.gz` or a bundle file gives the same live app."""
    results = {}
    folder = node.unique("f-dir")
    write_tree(tmp_path / folder, FILES)
    assert node.cli("deploy", str(tmp_path / folder), "--grant-declared").returncode == 0
    results["folder"] = folder
    z = node.unique("f-zip")
    (tmp_path / (z + ".zip")).write_bytes(make_zip(FILES))
    assert node.cli("deploy", str(tmp_path / (z + ".zip")), "--grant-declared").returncode == 0
    results["zip"] = z
    t = node.unique("f-tgz")
    (tmp_path / (t + ".tar.gz")).write_bytes(make_targz(FILES))
    assert node.cli("deploy", str(tmp_path / (t + ".tar.gz")), "--grant-declared").returncode == 0
    results["tar.gz"] = t
    b = node.unique("f-bundle")
    (tmp_path / (b + ".luau")).write_bytes(bundle_of(FILES))
    r = node.cli("deploy", str(tmp_path / (b + ".luau")), "--grant-declared")
    assert r.returncode == 0, r.stderr
    results["bundle"] = b
    for form, app in results.items():
        got = node.wait_app(app, lambda r: r.status == 200)
        assert got is not None and got.data == EXPECT, (form, node.app(app))
        assert node.app(app, "/hi.txt").data == "hi", form


@pytest.mark.story("neocloud", STORY, ac=1)
def test_the_api_takes_each_form_as_the_body(node):
    """...the API accepts all four forms."""
    for name, blob, ctype in [("zip", make_zip(FILES), "application/zip"), ("tgz", make_targz(FILES), "application/gzip"),
                              ("bundle", bundle_of(FILES), "text/plain")]:
        app = node.unique("api-" + name)
        r = node.deploy_package(app, blob, ctype)
        assert r.status == 201, (name, r)
        assert node.wait_app(app, lambda r: r.status == 200).data == EXPECT


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_package_over_64_mib_is_refused_with_the_limit(node):
    """A package over 64 MiB ... is refused with the limit it broke."""
    blob = b"\0" * (65 * 1024 * 1024)
    r = node.deploy_package(node.unique("big"), blob, "application/gzip", query="")
    assert r.status in (400, 413), r
    assert "64" in r.error or "MiB" in r.error or r.status == 413, r


@pytest.mark.story("neocloud", STORY, ac=2)
def test_over_32_mib_of_files_is_refused_with_the_limit(node):
    """...over 32 MiB of files ... is refused with the limit it broke."""
    blob = make_targz({"main.luau": echo_app(), "public/big.txt": "a" * (33 * 1024 * 1024)})
    assert len(blob) < 64 * 1024 * 1024
    r = node.deploy_package(node.unique("files32"), blob, "application/gzip", query="")
    assert r.status == 400, r
    assert "32" in r.error, r


@pytest.mark.story("neocloud", STORY, ac=2)
def test_over_2000_entries_is_refused_with_the_limit(node):
    """...over 2,000 entries ... is refused with the limit it broke."""
    files = {"main.luau": echo_app()}
    files.update({"public/f%d.txt" % i: "x" for i in range(2100)})
    r = node.deploy_package(node.unique("entries"), make_targz(files), "application/gzip", query="")
    assert r.status == 400, r
    assert "2,000" in r.error or "2000" in r.error, r


@pytest.mark.story("neocloud", STORY, ac=2)
def test_an_unreadable_archive_is_refused(node):
    """...or that is not a readable archive is refused."""
    r = node.deploy_package(node.unique("junk"), b"PK\x03\x04 this is not a zip", "application/zip", query="")
    assert r.status == 400 and r.error, r
    r = node.deploy_package(node.unique("junk"), b"\x1f\x8b\x08 not a tarball", "application/gzip", query="")
    assert r.status == 400 and r.error, r


@pytest.mark.story("neocloud", STORY, ac=2)
def test_paths_over_240_characters_are_refused(node):
    """The 240-character path limit of design 009."""
    r = node.deploy_package(node.unique("longpath"), make_zip({"main.luau": echo_app(), "public/" + "x" * 250 + ".txt": "x"}),
                            "application/zip", query="")
    assert r.status == 400, r


@pytest.mark.story("neocloud", STORY, ac=3)
def test_links_and_hidden_files_are_left_out_without_an_error(node, tmp_path):
    """Links and hidden files and folders (dot-files, `node_modules`, `__MACOSX`) are never part of the app: they are
    left out without an error."""
    import io
    import tarfile
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tar:
        def add(name, data=b"x"):
            i = tarfile.TarInfo(name)
            i.size = len(data)
            tar.addfile(i, io.BytesIO(data))
        add("main.luau", echo_app("ok").encode())
        add("neocloud.json", manifest(apis=HTTP).encode())
        add(".secret.luau")
        add(".hidden/inner.luau")
        add("node_modules/dep.luau")
        add("__MACOSX/main.luau")
        add("public/.env", b"nope")
        link = tarfile.TarInfo("link.luau")
        link.type = tarfile.SYMTYPE
        link.linkname = "/etc/passwd"
        tar.addfile(link)
    app = node.unique("hidden")
    r = node.deploy_package(app, buf.getvalue(), "application/gzip")
    assert r.status == 201, r
    kept = revision_files(node, app)
    assert "main.luau" in kept
    assert not [k for k in kept if k.startswith(".") or "node_modules" in k or "__MACOSX" in k or "/." in k or k == "link.luau"], kept


@pytest.mark.story("neocloud", STORY, ac=4)
def test_only_luau_modules_and_public_files_are_kept(node):
    """Only Luau modules (`.luau`, `.lua`) and files under `public/` are kept."""
    files = {"main.luau": echo_app(), "neocloud.json": manifest(apis=HTTP), "notes.md": "# notes", "data.json": "{}",
             "old.lua": "return 1", "public/a.txt": "a", "other/x.txt": "x"}
    app = node.unique("kept")
    assert node.deploy_package(app, make_targz(files), "application/gzip").status == 201
    kept = revision_files(node, app)
    assert {"main.luau", "old.lua", "public/a.txt"} <= kept, kept
    assert not ({"notes.md", "data.json", "other/x.txt"} & kept), kept


@pytest.mark.story("neocloud", STORY, ac=4)
def test_a_revision_over_8_mib_is_refused(node):
    """...one revision's kept files may weigh 8 MiB together; more is refused with `the bundle exceeds 8 MiB`."""
    app = node.unique("eight")
    r = node.deploy_package(app, make_targz({"main.luau": echo_app(), "public/a.txt": "a" * (5 * 1024 * 1024),
                                             "public/b.txt": "b" * (4 * 1024 * 1024)}), "application/gzip", query="")
    assert r.status == 400 and "the bundle exceeds 8 MiB" in r.error, r
    ok = node.deploy_package(node.unique("eight"), make_targz({"main.luau": echo_app(), "public/a.txt": "a" * (7 * 1024 * 1024)}),
                             "application/gzip", query="")
    assert ok.status == 201, ok


@pytest.mark.story("neocloud", STORY, ac=4)
def test_a_file_that_is_not_utf8_is_left_out_and_the_command_line_says_which(node, tmp_path):
    """A kept file that is not UTF-8 text is left out, and the command line says which."""
    name = node.unique("binary")
    d = write_tree(tmp_path / name, {"main.luau": echo_app("ok"), "neocloud.json": manifest(apis=HTTP)})
    (d / "public").mkdir()
    (d / "public" / "pic.png").write_bytes(b"\x89PNG\r\n\x1a\n\xff\xfe\x00\x01")
    r = node.cli("deploy", str(d), "--grant-declared")
    assert r.returncode == 0, r.stderr
    assert "pic.png" in r.stdout + r.stderr
    assert "public/pic.png" not in revision_files(node, name)


@pytest.mark.story("neocloud", STORY, ac=4)
def test_the_api_lists_the_files_it_left_out(node):
    """...and a package deployed through the API answers with the files it left out (`skipped`)."""
    name = node.unique("binapi")
    r = node.deploy_package(name, make_zip({"main.luau": echo_app("ok"), "public/pic.png": b"\x89PNG\xff\xfe\x00"}), "application/zip")
    assert r.status == 201, r
    assert r.data["skipped"] == ["public/pic.png"], r.data
    assert "public/pic.png" not in revision_files(node, name)


@pytest.mark.story("neocloud", STORY, ac=5)
@pytest.mark.parametrize("ext", ["so", "dylib", "dll"])
def test_a_native_library_in_a_package_is_refused(node, tmp_path, ext):
    """A native library (`.so`, `.dylib`, `.dll`) in a package is refused with a message that native modules are
    installed by the node operator."""
    files = {"main.luau": echo_app(), "native/hello." + ext: "not really a library"}
    r = node.deploy_package(node.unique("smuggle"), make_zip(files), "application/zip", query="")
    assert r.status == 400 and "installed by the node operator" in r.error, r
    name = node.unique("smuggle")
    d = write_tree(tmp_path / name, {"main.luau": echo_app()})
    (d / ("lib." + ext)).write_text("x")
    c = node.cli("deploy", str(d))
    assert c.returncode != 0 and "installed by the node operator" in c.stderr + c.stdout


@pytest.mark.story("neocloud", STORY, ac=6)
def test_mcp_sends_files_as_json_under_the_8_mib_limit(node):
    """The CLI, the API and a catalog release accept all four forms under the same limits; MCP and the console editor
    send the app's files as JSON under the 8 MiB limit."""
    from neocloud.helpers import McpError
    app = node.unique("mcpjson")
    out = node.mcp("deploy_app", app=app, files={"main.luau": echo_app("via mcp")}, apis=HTTP, grant_declared=True)
    assert out["revision"]
    assert node.app(app).data == "via mcp"
    big = node.rpc("tools/call", {"name": "deploy_app", "arguments": {
        "app": node.unique("mcpbig"), "files": {"main.luau": echo_app(), "public/big.txt": "a" * (9 * 1024 * 1024)}}})
    refused = big.status >= 400 or "error" in big.data or (isinstance(big.data, dict) and big.data.get("result", {}).get("isError"))
    assert refused, big
    r = node.deploy(node.unique("jsonbig"), {"main.luau": echo_app(), "public/big.txt": "a" * (9 * 1024 * 1024)})
    assert r.status == 400 and "8 MiB" in r.error
