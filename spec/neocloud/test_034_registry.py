"""Story 034: Let apps register in the desktop."""
import pytest

from neocloud.helpers import HTTP, routed, until

STORY = "034"
DESKTOP = routed('return registry:list()', 'local registry = require("kv://DESKTOP/registry")')
CLIENT = routed('''
  local ok, problem = pcall(function()
    require("kv://DESKTOP/registry"):put("client", { title = "Client", url = "/apps/client/" })
  end)
  return if ok then "registered" else http.response(503, { error = tostring(problem) })
''')


def deploy_desktop(node, app):
    return node.deploy(app, {"main.luau": DESKTOP.replace("DESKTOP", app)},
                       resources={"kv": {"registry": {"share": "*"}}},
                       resource_allowlist=[f"kv://{app}/registry"])


def deploy_client(node, app, desktop):
    return node.deploy(app, {"main.luau": CLIENT.replace("DESKTOP", desktop)},
                       resource_allowlist=[f"kv://{desktop}/registry"])


@pytest.mark.story("neocloud", STORY, ac=1)
def test_an_app_writes_to_the_desktops_shared_registry(node):
    """The desktop app owns a registry KV namespace and an app registers through its allowlisted URI."""
    desktop, app = node.unique("desktop"), node.unique("client")
    assert deploy_desktop(node, desktop).status == 201
    assert deploy_client(node, app, desktop).status == 201
    assert node.app(app).text == "registered"
    entries = until(lambda: node.app(desktop).data, 5, 0.25)
    assert entries[0]["key"] == "client"
    assert entries[0]["value"] == {"title": "Client", "url": "/apps/client/"}


@pytest.mark.story("neocloud", STORY, ac=2)
def test_an_entry_is_readable_by_the_desktop_at_once(node):
    """The registry owner can read the app's new entry immediately."""
    desktop, app = node.unique("desktop"), node.unique("client")
    assert deploy_desktop(node, desktop).status == 201
    assert deploy_client(node, app, desktop).status == 201
    assert node.app(app).text == "registered"
    assert node.app(desktop).data


@pytest.mark.story("neocloud", STORY, ac=3)
def test_an_app_can_deploy_before_the_desktop(node):
    """The app can handle an absent desktop and register when it deploys."""
    desktop, app = node.unique("late-desktop"), node.unique("client")
    assert deploy_client(node, app, desktop).status == 201
    missing = node.app(app)
    assert missing.status == 503 and "isn't deployed" in missing.error
    assert deploy_desktop(node, desktop).status == 201
    assert node.app(app).text == "registered"
