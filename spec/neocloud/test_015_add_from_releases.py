"""Story 015: Add an app from releases (the API behind the Projects screen's "Add from releases")."""
import pytest

from harness import target
from neocloud.helpers import HTTP_ONLY, app_archive, release_of, same, view

STORY = "015"
GH = lambda hosts, **kw: dict({"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN}, **kw)
GL = lambda hosts, **kw: dict({"kind": "gitlab", "url": hosts.gl_origin, "token": hosts.GL_TOKEN}, **kw)


def put(node, app, body):
    return node.put("/api/apps/%s/source" % app, body)


@pytest.fixture
def one_release(hosts):
    if not hosts.releases:
        hosts.publish("v1.0.0", {"alpha-1.0.0.tar.gz": app_archive("v1.0.0"), "beta-1.0.0.tar.gz": app_archive("v1.0.0")})
    return hosts


@pytest.mark.story("neocloud", STORY, ac=1)
def test_an_app_is_added_from_github_or_gitlab_with_host_repository_token_pattern_and_switch(source_node, one_release):
    """Projects offers Add from releases: an app name, GitHub or GitLab, a host, the repository or its URL, an optional
    token, an asset pattern and an auto-deploy switch (the API takes each)."""
    h = one_release
    kinds = source_node.get("/api/sources").data["kinds"]
    assert [k["kind"] for k in kinds] == ["github", "gitlab"]
    a = source_node.unique("gh")
    r = put(source_node, a, GH(h, location="acme/apps", asset="alpha-*.tar.gz", auto_deploy=False))
    assert r.status == 200 and r.data["kind"] == "github" and r.data["auto_deploy"] is False, r
    b = source_node.unique("ghurl")
    r = put(source_node, b, GH(h, location="%s/acme/apps/releases" % h.gh_origin, asset="alpha-*.tar.gz"))
    assert r.status == 200 and r.data["location"].endswith("acme/apps"), r.data
    c = source_node.unique("gl")
    r = put(source_node, c, GL(h, location="team/apps", asset="alpha-*.tar.gz"))
    assert r.status == 200 and r.data["kind"] == "gitlab" and r.data["who"] == "signed in as root", r.data


@pytest.mark.story("neocloud", STORY, ac=2)
def test_the_host_repository_and_token_are_checked_before_anything_is_stored(source_node, one_release):
    """The host, repository and token are checked before anything is stored; a failure says which of them is wrong."""
    h = one_release
    a = source_node.unique("bad")
    wrong = put(source_node, a, GH(h, token="nope", location="acme/apps"))
    assert wrong.status == 400 and "refused the token" in wrong.error, wrong
    assert source_node.get("/api/apps/%s/source" % a).status == 404, "nothing stored"
    nowhere = put(source_node, a, GH(h, location="acme/secret"))
    assert nowhere.status == 400 and nowhere.error, nowhere
    assert source_node.get("/api/apps/%s/source" % a).status == 404
    unreachable = put(source_node, a, {"kind": "github", "url": "http://127.0.0.1:9", "token": "x", "location": "acme/apps"})
    assert unreachable.status == 400 and unreachable.error, unreachable
    assert source_node.get("/api/apps/%s/source" % a).status == 404
    assert "gh-token" not in wrong.text + nowhere.text


@pytest.mark.story("neocloud", STORY, ac=3)
def test_the_token_is_never_shown_again_and_goes_only_to_its_own_host(source_node, one_release):
    """The token is stored encrypted, is never shown again and is sent only to its own host (a release asset on another
    host downloads without it)."""
    h = one_release
    a = source_node.unique("tok")
    r = put(source_node, a, GL(h, location="team/apps", asset="mirror.tar.gz"))
    assert r.status == 200 and r.data["token"] is True
    source_node.post("/api/apps/%s/source/releases/v1.0.0/accept" % a)
    shown = [view(source_node, a), source_node.get("/api/projects").data, source_node.mcp("catalog_app", app=a)]
    assert all(h.GL_TOKEN not in str(x) for x in shown)
    assert source_node.get("/api/apps/%s/source" % a).data["live"] == "v1.0.0", "the mirror asset on another host downloads"
    assert h.leaks == [], "a token reached the storage host: %s" % h.leaks


@pytest.mark.story("neocloud", STORY, ac=3)
def test_the_token_is_encrypted_even_without_a_cluster_key_on_a_single_node(fresh_node):
    """...the token is stored encrypted (a single node with no cluster key makes one, as for secrets)."""
    if target.is_docker():
        pytest.skip("docker target: the stack's nodes share a Postgres, so they are a cluster and must be given a key")
    assert fresh_node("spec-autokey-token").get("/api/platform").data["security"]["secrets_encrypted"] is True


@pytest.mark.story("neocloud", STORY, ac=3)
def test_with_a_cluster_key_secrets_and_tokens_are_encrypted(fresh_node):
    """...stored encrypted: a node with a cluster key reports it."""
    n = fresh_node("spec-keyed", args=["--cluster-key", "spec-cluster-key-0123456789"])
    assert n.get("/api/platform").data["security"]["secrets_encrypted"] is True


@pytest.mark.story("neocloud", STORY, ac=4)
def test_several_apps_come_from_one_repository_by_asset_pattern(source_node, one_release):
    """Several apps can come from one repository by giving each its own asset pattern."""
    h = one_release
    a, b = source_node.unique("alpha"), source_node.unique("beta")
    assert put(source_node, a, GH(h, location="acme/apps", asset="alpha-*.tar.gz")).status == 200
    assert put(source_node, b, GH(h, location="acme/apps", asset="beta-*.tar.gz")).status == 200
    for app in (a, b):
        assert release_of(view(source_node, app), "v1.0.0")["status"] in ("deployed", "needs-approval")
    assert release_of(view(source_node, a), "v1.0.0")["asset"] == "alpha-1.0.0.tar.gz"
    assert release_of(view(source_node, b), "v1.0.0")["asset"] == "beta-1.0.0.tar.gz"
    c = source_node.unique("nopattern")
    v = put(source_node, c, GH(h, location="acme/apps")).data
    assert "2 assets match" in release_of(v, "v1.0.0")["error"] and release_of(v, "v1.0.0")["status"] == "no-asset"


@pytest.mark.story("neocloud", STORY, ac=5)
def test_no_platform_wide_source_or_account_is_required_or_offered(source_node):
    """No platform-wide source or account is required or offered."""
    assert source_node.get("/api/connections").status == 404
    assert source_node.get("/api/platform").status == 200
    flags = source_node.binary
    import subprocess
    out = subprocess.run([str(flags), "serve", "--help"], stdout=subprocess.PIPE, universal_newlines=True).stdout
    assert "github" not in out.lower() and "gitlab" not in out.lower()


@pytest.mark.story("neocloud", STORY, ac=6)
def test_an_app_added_from_releases_is_a_draft_until_a_release_is_live(source_node, one_release):
    """An app added from releases is a draft, not served, until a release is live; a first release that declares modules
    waits for approval."""
    h = one_release
    a = source_node.unique("draft")
    v = put(source_node, a, GH(h, location="acme/apps", asset="alpha-*.tar.gz")).data
    assert v["live"] is None
    r = release_of(v, "v1.0.0")
    assert r["status"] == "needs-approval" and r["needs_approval"] is True and r["extra"] == HTTP_ONLY, r
    assert source_node.app(a).status != 200
    project = [p for p in source_node.get("/api/projects").data["projects"] if p["name"] == a][0]
    assert project["revision"] is None and project["source"]["needs_approval"] == "v1.0.0"
    assert source_node.grants(a)["granted"] == [], "nothing is granted before a person accepts"
    assert source_node.post("/api/apps/%s/source/releases/v1.0.0/accept" % a).status == 201
    assert source_node.wait_app(a, lambda r: r.status == 200).text == "v1.0.0"
