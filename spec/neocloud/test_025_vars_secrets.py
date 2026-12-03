"""Story 025: Set variables and secrets."""
import time

import pytest

from harness import target
from neocloud.helpers import HTTP, psql, routed, until

STORY = "025"
APIS = HTTP + ["neocloud:env", "lib:json"]
CODE = routed('''
  local v = env.get(req.path:sub(2))
  if v == nil then return http.response(404, "unset") end
  return v''', 'local env = require("neocloud:env")')


@pytest.mark.story("neocloud", STORY, ac=1)
def test_env_get_returns_a_variable_then_a_secret_of_that_name(node):
    """`neocloud:env` `get` returns a variable, then a secret of that name (a secret wins a name clash)."""
    app = node.unique("env")
    assert node.deploy(app, {"main.luau": CODE}, apis=APIS, vars={"GREETING": "hello", "BOTH": "from-var"}).status == 201
    assert node.app(app, "/GREETING").text == "hello"
    assert node.app(app, "/MISSING").status == 404
    assert node.put("/api/apps/%s/secrets/KEY" % app, {"value": "s3cret"}).status in (200, 204)
    assert node.wait_app(app, lambda r: r.text == "s3cret", "/KEY")
    node.put("/api/apps/%s/secrets/BOTH" % app, {"value": "from-secret"})
    assert node.wait_app(app, lambda r: r.text == "from-secret", "/BOTH"), "a secret wins a name clash"


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_secret_can_be_set_and_deleted_but_never_read_back(node):
    """A secret's value can be set and deleted but never read back through the console, API, CLI or MCP."""
    app = node.unique("secret")
    node.deploy(app, {"main.luau": CODE}, apis=APIS)
    value = "very-secret-value-4711"
    assert node.put("/api/apps/%s/secrets/TOKEN" % app, {"value": value}).status in (200, 204)
    listed = node.get("/api/apps/%s/secrets" % app)
    assert listed.data == {"secrets": ["TOKEN"]} and value not in listed.text
    assert node.get("/api/apps/%s/secrets/TOKEN" % app).status in (404, 405)
    assert node.mcp("list_secrets", app=app) == ["TOKEN"]
    assert value not in node.cli("secret", "list", app).stdout
    for r in (node.get("/api/projects"), node.get("/api/apps/%s/deployments" % app), node.get("/api/apps/%s/grants" % app)):
        assert value not in r.text
    assert node.delete("/api/apps/%s/secrets/TOKEN" % app).status in (200, 204)
    assert node.get("/api/apps/%s/secrets" % app).data == {"secrets": []}
    assert node.mcp("delete_secret", app=app, name="NOPE") is not None


@pytest.mark.story("neocloud", STORY, ac=3)
def test_secrets_are_stored_encrypted_with_the_cluster_key(fresh_node):
    """Secrets are stored encrypted with the cluster key."""
    n = fresh_node("spec-keyed2", args=["--cluster-key", "spec-cluster-key-abcdefghij"])
    assert n.get("/api/platform").data["security"]["secrets_encrypted"] is True
    n.deploy("sealed", {"main.luau": CODE}, apis=APIS)
    n.put("/api/apps/sealed/secrets/K", {"value": "plain-text-value"})
    stored = psql(n, "select value from secrets where app = 'sealed'")
    if stored is None:
        pytest.skip("no psql from the embedded server's binaries to read the stored value")
    assert stored and "plain-text-value" not in stored and stored.startswith("v1:"), stored
    assert n.wait_app("sealed", lambda r: r.text == "plain-text-value", "/K"), "and it still decrypts for the app"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_single_node_with_no_cluster_key_makes_one_and_encrypts(fresh_node):
    """Secrets are stored encrypted (a single node with no cluster key makes one on its first start and keeps it
    beside its data, so the secrets stay readable after a restart)."""
    if target.is_docker():
        pytest.skip("docker target: the stack's nodes share a Postgres, so they are a cluster and must be given a key")
    n = fresh_node("spec-autokey")
    assert n.get("/api/platform").data["security"]["secrets_encrypted"] is True
    n.deploy("sealed", {"main.luau": CODE}, apis=APIS)
    n.put("/api/apps/sealed/secrets/K", {"value": "plain-text-value"})
    stored = psql(n, "select value from secrets where app = 'sealed'")
    assert stored is None or (stored.startswith("v1:") and "plain-text-value" not in stored), stored
    assert (n.data_dir / "cluster.key").is_file()
    n.restart()
    assert n.wait_app("sealed", lambda r: r.text == "plain-text-value", "/K", timeout=30), "the secret is unreadable after a restart"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_cluster_node_with_no_key_says_so_loudly(fresh_node):
    """...a cluster node (a shared database) given no cluster key stores plain text and warns loudly at start (every node
    must be given the same key)."""
    if not target.is_docker():
        pytest.skip("a cluster needs a Postgres server of its own: the embedded one is a single node's, and keyed")
    n = fresh_node("spec-nokey")
    assert n.get("/api/platform").data["security"]["secrets_encrypted"] is False
    assert until(lambda: "NO CLUSTER KEY" in n.log, 10), n.log[-400:]


@pytest.mark.story("neocloud", STORY, ac=4)
def test_the_cli_takes_the_value_from_an_argument_or_standard_input(node):
    """`neocloud secret set` takes the value from an argument or from standard input."""
    app = node.unique("cli")
    node.deploy(app, {"main.luau": CODE}, apis=APIS)
    assert node.cli("secret", "set", app, "FROM_ARG", "arg-value").returncode == 0
    assert node.cli("secret", "set", app, "FROM_STDIN", input="stdin-value\n").returncode == 0
    assert node.wait_app(app, lambda r: r.text == "arg-value", "/FROM_ARG")
    assert node.wait_app(app, lambda r: r.text.strip() == "stdin-value", "/FROM_STDIN")
    assert node.cli("secret", "list", app).stdout.split() == ["FROM_ARG", "FROM_STDIN"]
    assert node.cli("secret", "delete", app, "FROM_ARG").returncode == 0
    assert node.get("/api/apps/%s/secrets" % app).data == {"secrets": ["FROM_STDIN"]}


@pytest.mark.story("neocloud", STORY, ac=5)
def test_setting_or_deleting_a_secret_applies_on_every_node_without_a_new_revision(node, node_b):
    """Setting or deleting a secret applies on every node without a new revision."""
    app = node.unique("every")
    node.deploy(app, {"main.luau": CODE}, apis=APIS)
    rev = node.get("/api/apps").data["apps"][app]
    for n in (node, node_b):
        assert n.app(app, "/ROTATE").status == 404
    node.put("/api/apps/%s/secrets/ROTATE" % app, {"value": "one"})
    for n in (node, node_b):
        assert until(lambda: n.app(app, "/ROTATE").text == "one", 5, 0.1), n.name
    node.delete("/api/apps/%s/secrets/ROTATE" % app)
    for n in (node, node_b):
        assert until(lambda: n.app(app, "/ROTATE").status == 404, 5, 0.1), n.name
    assert node.get("/api/apps").data["apps"][app] == rev
    assert len(node.get("/api/apps/%s/deployments" % app).data["revisions"]) == 1
