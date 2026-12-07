"""Story 022: Use my own SQL database."""
import time

import pytest

from neocloud.helpers import HTTP, routed

STORY = "022"
SQLAPP = routed('''
  if req.path == "/setup" then
    sql.exec("CREATE TABLE IF NOT EXISTS notes (id serial PRIMARY KEY, text text NOT NULL)")
    return "ok"
  end
  if req.path == "/insert" then return sql.query("INSERT INTO notes (text) VALUES ($1) RETURNING id, text", { "hello" }) end
  if req.path == "/batch" then
    local ok = pcall(sql.batch, { { sql = "INSERT INTO notes (text) VALUES ($1)", params = { "in a batch" } },
                                  { sql = "INSERT INTO notes (text) VALUES (NULL)" } })
    local out = json.object()
    out:set("failed", not ok)
    out:set("count", sql.query("SELECT count(*)::int AS n FROM notes"):get(1):get("n"))
    return out
  end
  if req.path == "/batch-ok" then
    sql.batch({ { sql = "INSERT INTO notes (text) VALUES ('a')" }, { sql = "INSERT INTO notes (text) VALUES ('b')" } })
    return "ok"
  end
  if req.path == "/rows" then return sql.query("SELECT id, text FROM notes ORDER BY id") end
  if req.path == "/doc" then
    return sql.query("SELECT json_build_object('count', count(*), 'texts', json_agg(text ORDER BY id)) AS doc FROM notes"):get(1):get("doc")
  end
  if req.path == "/who" then return sql.batch({ { sql = "RESET ROLE" }, { sql = "SELECT current_user::text AS who, session_user::text AS session", rows = true } }) end
  if req.path == "/attacks" then
    local out = {}
    for _, attack in ipairs(attacks) do
      local ok_exec = pcall(function() sql.exec(attack) end)
      local ok_batch = pcall(function() sql.batch({ { sql = "RESET ROLE" }, { sql = attack } }) end)
      local ok_query = pcall(function() return sql.query(attack) end)
      table.insert(out, { sql = attack, exec = ok_exec, batch = ok_batch, query = ok_query })
    end
    return out
  end
  if req.path == "/me" then return sql.query("SELECT current_user::text AS who") end''', '''
local sql = require("neocloud:sql")
local json = require("@neoc/json")
local attacks = {
  "SET ROLE postgres", "SET SESSION AUTHORIZATION postgres",
  "SELECT * FROM public.secrets", "SELECT * FROM public.apps", "CREATE TABLE public.leak (v text)",
  "SELECT * FROM pg_authid", "CREATE ROLE intruder LOGIN", "DROP SCHEMA public CASCADE", "ALTER ROLE postgres PASSWORD 'x'",
}''')
APIS = HTTP + ["neocloud:sql", "@neoc/json"]


@pytest.fixture(scope="module")
def app(node):
    name = node.unique("sql")
    assert node.deploy(name, {"main.luau": SQLAPP}, apis=APIS).status == 201
    assert node.app(name, "/setup").text == "ok"
    return name


@pytest.mark.story("neocloud", STORY, ac=1)
def test_query_exec_and_batch_run_in_the_apps_own_schema_and_a_batch_is_one_transaction(node, app):
    """`query`, `exec` and `batch` (one transaction) run against the app's own schema."""
    assert node.app(app, "/insert").data[0]["text"] == "hello"
    b = node.app(app, "/batch").data
    assert b["failed"] is True and b["count"] == 1, "the failing batch rolled back whole"
    assert node.app(app, "/batch-ok").text == "ok"
    assert len(node.app(app, "/rows").data) == 3


@pytest.mark.story("neocloud", STORY, ac=2)
def test_the_apps_login_cannot_escape(node, app):
    """The app's login cannot read or write the platform's tables, another app's schema or any role; a statement trying
    to is refused."""
    who = node.app(app, "/who").data
    assert "nc_app_" in str(who) and "postgres" not in str(who), who
    attacks = node.app(app, "/attacks").data
    assert len(attacks) == 9
    leaked = [a for a in attacks if a["exec"] or a["batch"] or a["query"]]
    assert leaked == [], leaked
    assert len(node.app(app, "/rows").data) >= 3, "its own data is untouched"
    other = node.unique("sqlother")
    node.deploy(other, {"main.luau": SQLAPP}, apis=APIS)
    node.app(other, "/setup")
    schema_attack = node.post("/api/apps/%s/sql" % app, {"sql": "SELECT * FROM %s.notes" % node.app(other, "/me").data[0]["who"].replace("nc_app_", "nc_app_")})
    assert schema_attack.status == 400
    guess = node.post("/api/apps/%s/sql" % app, {"sql": 'SELECT * FROM "%s".notes' % other})
    assert guess.status == 400, "another app's schema is refused"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_rows_come_back_as_one_handle_and_postgres_can_build_the_whole_document(node, app):
    """Rows come back as one handle; Postgres can build the whole response document."""
    rows = node.app(app, "/rows")
    assert rows.headers["content-type"].startswith("application/json") and rows.data[0]["text"] == "hello"
    doc = node.app(app, "/doc").data
    assert doc["count"] == len(doc["texts"]) and doc["texts"][0] == "hello"


@pytest.mark.story("neocloud", STORY, ac=4)
def test_the_console_runner_and_the_mcp_sql_tool_run_as_that_app(node, app):
    """The SQL runner in the console and the MCP `sql` tool run as that app."""
    me = node.app(app, "/me").data[0]["who"]
    api = node.post("/api/apps/%s/sql" % app, {"sql": "select current_user::text as who"})
    assert api.status == 200 and api.data["rows"][0]["who"] == me
    assert node.mcp("sql", app=app, sql="select current_user::text as who")["rows"][0]["who"] == me
    assert node.post("/api/apps/%s/sql" % app, {"sql": "select * from public.secrets"}).status == 400
    assert node.post("/api/apps/%s/sql" % app, {"sql": "select count(*)::int as n from notes", "rows": True}).data["rows"][0]["n"] >= 3
    failing = node.post("/api/apps/%s/sql" % app, {"sql": "selec nonsense"})
    assert failing.status == 400 and failing.error


@pytest.mark.story("neocloud", STORY, ac=5)
def test_a_statement_is_stopped_after_ten_seconds(node, app):
    """A statement is stopped after 10 seconds."""
    began = time.time()
    r = node.post("/api/apps/%s/sql" % app, {"sql": "select pg_sleep(30)"}, timeout=40)
    took = time.time() - began
    assert r.status == 400, r
    assert 9 <= took <= 14, "stopped after %.1f s" % took
