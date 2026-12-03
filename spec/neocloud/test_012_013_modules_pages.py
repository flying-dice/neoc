"""Stories 012 and 013: the Environment page's data (the screen itself is covered by Storybook), and deciding on
modules when deploying directly."""
import pexpect
import pytest

from neocloud.helpers import HTTP, clean_env, echo_app, manifest, same, write_tree

UI_ONLY = "console behaviour is covered by Storybook (RemoveModuleDialog, ModulesCard, Environment); the API behind it is tested elsewhere in this file"


@pytest.mark.story("neocloud", "012", ac=1)
def test_the_grants_view_lists_declared_granted_and_pending(node):
    """The Environment page lists the app's modules as declared and granted, with any that are declared but pending
    marked."""
    app = node.unique("env")
    node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": echo_app()}, "apis": HTTP + ["lib:json", "std:time"], "grant": HTTP})
    g = node.grants(app)
    assert same(g["declared"], HTTP + ["lib:json", "std:time"])
    assert same(g["granted"], HTTP)
    assert same(g["pending"], ["lib:json", "std:time"])


@pytest.mark.story("neocloud", "012", ac=2)
def test_the_offered_modules_are_grouped_by_kind_with_a_summary(node):
    """Adding a module opens a dialog with a search box and the offered modules grouped (Platform, Standard, Library,
    Vendor, Native): the view carries each offered module's kind and summary."""
    app = node.unique("env")
    node.deploy(app)
    offered = node.grants(app)["offered"]
    assert {o["kind"] for o in offered} == {"platform", "std", "lib", "vnd"}
    assert all(o["summary"] and o["module"].split(":")[0] in ("neocloud", "std", "lib", "vnd") for o in offered)


@pytest.mark.story("neocloud", "012", ac=2)
def test_native_modules_are_a_fifth_group(native_node):
    """...Native: an operator's module is offered with kind `native` and the operator's summary."""
    app = native_node.unique("env")
    native_node.deploy(app)
    mod = [o for o in native_node.grants(app)["offered"] if o["module"] == "hello_native"]
    assert mod and mod[0]["kind"] == "native" and mod[0]["summary"] == "Greets people, natively"


@pytest.mark.story("neocloud", "012", ac=3)
@pytest.mark.skip(reason="search and the not-yet-granted filter are console behaviour: " + UI_ONLY)
def test_search_narrows_the_list():
    """Typing in the search box narrows the list by words in a module's name or summary; the dialog lists only modules
    the app does not have yet."""


@pytest.mark.story("neocloud", "012", ac=4)
@pytest.mark.skip(reason="the confirmation is a console dialog: " + UI_ONLY)
def test_removing_a_module_asks_for_confirmation():
    """Removing a module asks for confirmation naming the app and the module."""


@pytest.mark.story("neocloud", "012", ac=5)
@pytest.mark.skip(reason="a filtered list is console layout: " + UI_ONLY)
def test_the_page_never_shows_one_long_unfiltered_list():
    """The page never shows one long unfiltered list of every module."""


@pytest.mark.story("neocloud", "012", ac=6)
def test_the_history_of_module_changes_names_who_made_each(node):
    """The Environment page shows, per app, the history of changes to its modules with who or what made each."""
    app = node.unique("hist")
    node.deploy(app)
    node.post("/api/apps/%s/grants/lib:json?by=cli" % app)
    node.post("/api/apps/%s/grants/lib:csv?by=dev" % app)
    node.mcp("grant_module", app=app, module="std:time")
    node.delete("/api/apps/%s/grants/lib:json" % app)
    h = node.history(app)
    assert h[0]["module"] == "lib:json" and h[0]["action"] == "revoked" and h[0]["by"] == "console" and isinstance(h[0]["at"], float)
    by = {(e["module"], e["action"]): e["by"] for e in h}
    assert by[("lib:json", "granted")] == "cli" and by[("lib:csv", "granted")] == "dev" and by[("std:time", "granted")] == "mcp"
    assert node.mcp("grant_history", app=app)["history"][0]["by"] == "console"
    assert node.get("/api/apps/ghost-%s/grants-history" % app).status == 404


@pytest.mark.story("neocloud", "012", ac=7)
@pytest.mark.skip(reason="keyboard navigation of the dialog is console behaviour: " + UI_ONLY)
def test_arrow_keys_enter_and_escape_drive_the_dialog():
    """Arrow keys move through the dialog's results, Enter adds the highlighted module and closes it, Escape closes it."""


# -- story 013 ---------------------------------------------------------------------------------------------------------

@pytest.mark.story("neocloud", "013", ac=1)
def test_a_direct_deploy_reports_granted_and_pending(node):
    """A direct deploy reports which declared modules were granted and which are pending."""
    app = node.unique("report")
    r = node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": echo_app()}, "apis": HTTP + ["lib:json"], "grant": HTTP})
    assert r.status == 201 and r.data["granted"] == HTTP and r.data["pending"] == ["lib:json"], r.data
    cli_app = write_tree(node.root / node.unique("cliapp"), {"main.luau": echo_app(), "neocloud.json": manifest(apis=HTTP + ["lib:json"])})
    out = node.cli("deploy", str(cli_app))
    assert "declares modules that aren't granted" in out.stdout and "lib:json" in out.stdout


@pytest.mark.story("neocloud", "013", ac=2)
def test_without_a_grant_request_declared_modules_stay_pending_and_the_app_runs_without_them(node):
    """Without a grant request, newly declared modules stay pending and the app runs without them (the revision goes
    live; the app fails at the first `require` of a module it was not granted)."""
    app = node.unique("nogrant")
    ok = node.deploy(app, {"main.luau": echo_app("fine")}, apis=HTTP, grant=False)
    assert ok.status == 201 and ok.data["pending"] == HTTP
    assert node.get("/api/apps").data["apps"][app] == ok.data["revision"], "the revision is live"
    assert node.app(app).status >= 500, "the app needs neocloud:http, which is pending"
    assert node.wait_log(app, "neocloud:http isn't granted to %s" % app, level="error")


@pytest.mark.story("neocloud", "013", ac=3)
def test_grant_declared_grants_everything_the_manifest_declares(node):
    """`neocloud deploy --grant-declared` grants everything the manifest declares."""
    name = node.unique("gd")
    d = write_tree(node.root / name, {"main.luau": echo_app(), "neocloud.json": manifest(apis=HTTP + ["lib:json", "std:time"])})
    assert node.cli("deploy", str(d), "--grant-declared").returncode == 0
    assert same(node.grants(name)["granted"], HTTP + ["lib:json", "std:time"])
    assert node.grants(name)["pending"] == []


@pytest.mark.story("neocloud", "013", ac=3)
@pytest.mark.pty
@pytest.mark.parametrize("answer,granted", [("y", True), ("n", False)])
def test_on_a_terminal_without_the_flag_the_command_asks(node, answer, granted):
    """...on a terminal without it, the command asks."""
    name = node.unique("ask")
    d = write_tree(node.root / name, {"main.luau": echo_app(), "neocloud.json": manifest(apis=HTTP + ["lib:json"])})
    c = pexpect.spawn(str(node.binary), ["deploy", str(d), "--url", node.url], encoding="utf-8", timeout=60, env=clean_env())
    c.expect(r"Grant them to %s\? \[y/N\]" % name)
    c.sendline(answer)
    c.expect(pexpect.EOF)
    c.close()
    assert (node.grants(name)["pending"] == []) is granted
    assert (len(node.grants(name)["granted"]) == 2) is granted


@pytest.mark.story("neocloud", "013", ac=3)
def test_off_a_terminal_it_says_how_to_grant(node):
    """...off a terminal the app is live and the command prints how to grant."""
    name = node.unique("noterm")
    d = write_tree(node.root / name, {"main.luau": echo_app(), "neocloud.json": manifest(apis=HTTP)})
    r = node.cli("deploy", str(d))
    assert r.returncode == 0 and "is live as" in r.stdout and "--grant-declared" in r.stdout and "Environment" in r.stdout


@pytest.mark.story("neocloud", "013", ac=4)
def test_the_pending_modules_are_shown_for_the_operator_to_grant(node):
    """The Environment page shows the pending modules for the operator to grant (the grants view and the project
    summary carry them, and granting clears them)."""
    app = node.unique("pending")
    node.deploy(app, {"main.luau": echo_app()}, apis=HTTP + ["lib:json"], grant=False)
    proj = [p for p in node.get("/api/projects").data["projects"] if p["name"] == app][0]
    assert same(proj["pending"], HTTP + ["lib:json"]) and same(node.grants(app)["pending"], proj["pending"])
    node.post("/api/apps/%s/grants" % app, {"modules": HTTP + ["lib:json"]})
    assert node.grants(app)["pending"] == []


@pytest.mark.story("neocloud", "013", ac=5)
def test_a_deploy_can_name_modules_to_grant_that_the_manifest_does_not_declare(node):
    """A deploy can also name modules to grant (`grant`) that the manifest does not declare."""
    app = node.unique("extra")
    r = node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": echo_app()}, "apis": HTTP, "grant": HTTP + ["std:time"]})
    assert r.status == 201 and same(r.data["granted"], HTTP + ["std:time"]) and r.data["pending"] == []
    bad = node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": echo_app()}, "grant": ["lib:compile"]})
    assert bad.status == 400
