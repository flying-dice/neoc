"""Catalog halves of stories 004 and 006: a release accepts all four package forms under the same limits, and held and
prerelease releases are stored as previewable revisions."""
import pytest

from neocloud.helpers import HTTP_ONLY, app_archive, echo_text, release_of, until, view

GH = lambda hosts, **kw: dict({"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN, "location": "acme/apps"}, **kw)


def adopt(node, hosts, app, pattern, **kw):
    r = node.put("/api/apps/%s/source" % app, GH(hosts, asset=pattern, **kw))
    assert r.status == 200, r
    return r.data


@pytest.mark.story("neocloud", "004", ac=6)
@pytest.mark.parametrize("kind,asset", [("tar.gz", "form-{v}.tar.gz"), ("zip", "form-{v}.zip"), ("bundle", "form-{v}.luau")])
def test_a_catalog_release_accepts_a_tarball_a_zip_and_a_bundle(source_node, hosts, kind, asset):
    """The CLI, the API and a catalog release accept all four forms under the same limits (the folder form is the CLI's;
    a release asset is a .tar.gz, a .zip or a bundle file)."""
    hosts.publish("v1.0.0", {asset.format(v="1.0.0"): app_archive("v1.0.0", kind=kind)})
    app = source_node.unique("form-" + kind.replace(".", ""))
    v = adopt(source_node, hosts, app, "form-*")
    assert release_of(v, "v1.0.0")["status"] == "needs-approval", v
    assert source_node.post("/api/apps/%s/source/releases/v1.0.0/accept" % app).status == 201
    assert source_node.wait_app(app, lambda r: r.status == 200).text == "v1.0.0"
    assert release_of(view(source_node, app), "v1.0.0")["version"] == "1.0.0"


@pytest.mark.story("neocloud", "004", ac=6)
def test_an_archive_with_one_top_directory_deploys(source_node, hosts):
    """...(a release archive may hold the app in one top directory)."""
    hosts.publish("v1.0.0", {"nest-1.0.0.tar.gz": app_archive("v1.0.0", nested="the-app")})
    app = source_node.unique("nested")
    adopt(source_node, hosts, app, "nest-*")
    assert source_node.post("/api/apps/%s/source/releases/v1.0.0/accept" % app).status == 201
    assert source_node.wait_app(app, lambda r: r.status == 200).text == "v1.0.0"


@pytest.mark.story("neocloud", "004", ac=6)
def test_a_release_is_under_the_same_limits(source_node, hosts):
    """...under the same limits: a native library or an over-limit revision in a release is a failed release."""
    from neocloud.helpers import make_targz, manifest
    hosts.publish("v1.0.0", {
        "native-1.0.0.tar.gz": app_archive("v1.0.0", extra={"lib.so": "not for an app to carry"}),
        "big-1.0.0.tar.gz": make_targz({"main.luau": echo_text("x"), "neocloud.json": manifest(apis=HTTP_ONLY),
                                        "public/a.txt": "a" * (5 * 1024 * 1024), "public/b.txt": "b" * (4 * 1024 * 1024)}),
    })
    n = adopt(source_node, hosts, source_node.unique("smuggle"), "native-*")
    r = release_of(n, "v1.0.0")
    assert r["status"] == "failed" and "installed by the node operator" in r["error"], r
    b = adopt(source_node, hosts, source_node.unique("big"), "big-*")
    r = release_of(b, "v1.0.0")
    assert r["status"] == "failed" and "8 MiB" in r["error"], r


@pytest.mark.story("neocloud", "006", ac=3)
def test_newer_prereleases_appear_as_previews_when_auto_deploy_is_on(source_node, hosts):
    """Newer prereleases from the catalog appear as previews when auto-deploy is on."""
    hosts.publish("v1.0.0", {"pre-1.0.0.tar.gz": app_archive("v1.0.0")})
    app = source_node.unique("pre")
    adopt(source_node, hosts, app, "pre-*")
    source_node.post("/api/apps/%s/source/releases/v1.0.0/accept" % app)
    hosts.publish("v1.1.0-beta.1", {"pre-1.1.0-beta.1.tar.gz": app_archive("v1.1.0-beta.1")}, prerelease=True)
    source_node.post("/api/apps/%s/source/sync" % app)
    r = release_of(view(source_node, app), "v1.1.0-beta.1")
    assert r["status"] == "preview" and source_node.app("%s@%s" % (app, r["revision"])).text == "v1.1.0-beta.1"
    assert view(source_node, app)["live"] == "v1.0.0"
    off = source_node.unique("prenone")
    adopt(source_node, hosts, off, "pre-*", previews=False)
    source_node.post("/api/apps/%s/source/releases/v1.0.0/accept" % off)
    source_node.post("/api/apps/%s/source/sync" % off)
    assert release_of(view(source_node, off), "v1.1.0-beta.1")["status"] != "preview", "previews can be turned off"


@pytest.mark.story("neocloud", "006", ac=4)
def test_a_held_release_is_stored_as_a_revision_and_can_be_previewed_before_it_is_accepted(source_node, hosts):
    """A held release is stored as a revision and can be previewed before it is accepted."""
    hosts.publish("v1.0.0", {"hold-1.0.0.tar.gz": app_archive("v1.0.0")})
    app = source_node.unique("hold")
    adopt(source_node, hosts, app, "hold-*")
    source_node.post("/api/apps/%s/source/releases/v1.0.0/accept" % app)
    hosts.publish("v1.1.0", {"hold-1.1.0.tar.gz": app_archive("v1.1.0", apis=HTTP_ONLY + ["lib:json"])})
    source_node.post("/api/apps/%s/source/sync" % app)
    r = release_of(view(source_node, app), "v1.1.0")
    assert r["status"] == "needs-approval" and r["revision"], r
    revs = [x["id"] for x in source_node.get("/api/apps/%s/deployments" % app).data["revisions"]]
    assert r["revision"] in revs
    assert source_node.app(app).text == "v1.0.0"
    # previewed before acceptance (its declared module is not granted, but neocloud:http is, so it serves)
    assert source_node.app("%s@%s" % (app, r["revision"])).text == "v1.1.0"
