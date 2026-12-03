/**
 * Resources and bindings end to end: an owner app declares named KV namespaces, a queue and a SQL database, shares
 * some of them (read-write or read-only, with every app or named ones); a binder reaches them through bindings; an
 * outsider is refused at deploy time; revoking a share reloads the binder at once. Self-contained: it starts its own
 * node (embedded Postgres in a temporary directory).
 *
 *   cargo build -p neocloud && bun crates/neocloud/scripts/bindings.ts
 */
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const here = import.meta.dir;
const binary = process.env.NEOCLOUD_BIN ?? join(here, "../../../target/debug/neocloud");
const work = mkdtempSync(join(tmpdir(), "neocloud-bindings-"));
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
let failures = 0;
function check(label: string, ok: boolean, detail?: unknown) {
  console.log(`${ok ? "✓" : "✗"} ${label}${detail === undefined ? "" : `  ${typeof detail === "string" ? detail : JSON.stringify(detail)}`}`);
  if (!ok) failures++;
}

const port = 20000 + Math.floor(Math.random() * 20000);
const base = `http://127.0.0.1:${port}`;
const node = spawn(binary, ["serve", "--listen", `127.0.0.1:${port}`, "--node", "bindings-test", "--data-dir", join(work, "node")], { stdio: ["ignore", "ignore", "pipe"] });
let log = "";
node.stderr.on("data", (chunk) => (log += chunk));

async function call(path: string, init: { method?: string; json?: unknown } = {}) {
  const response = await fetch(`${base}${path}`, {
    method: init.method ?? "GET",
    headers: init.json === undefined ? {} : { "content-type": "application/json" },
    body: init.json === undefined ? undefined : JSON.stringify(init.json),
  });
  const text = await response.text();
  let data: any = text;
  try { data = JSON.parse(text); } catch { /* text */ }
  return { status: response.status, data };
}
// zero trust: each app declares the modules it requires in "apis", and the deploy grants what is declared
const deploy = (app: string, bundle: Record<string, unknown>) => call(`/api/apps/${app}/deployments`, { method: "POST", json: { grant_declared: true, ...bundle } });
async function until<T>(what: () => Promise<T | undefined>, ms: number): Promise<T | undefined> {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const value = await what().catch(() => undefined);
    if (value !== undefined) return value;
    await sleep(250);
  }
  return undefined;
}

// the owner: a registry everyone may write, a catalog one app may read, a queue one app may send to, a ledger
// database every app may read; it binds its own registry and ledger to read and write them itself
const ownerCode = `
local http = require("neocloud:http")
local kv = require("neocloud:kv")
local sql = require("neocloud:sql")
local queue = require("neocloud:queue")
local registry = kv.bind("REGISTRY")
local catalog = kv.bind("CATALOG")
local ledger = sql.bind("LEDGER")

http.on_request(function(req)
  if req.path == "/registry" then
    return registry:list()
  elseif req.path == "/seed" then
    catalog:put("featured", { app = "notes" })
    ledger:exec("CREATE TABLE IF NOT EXISTS entries (id serial PRIMARY KEY, amount int)")
    ledger:exec("INSERT INTO entries (amount) VALUES ($1)", { 42 })
    return { seeded = true }
  elseif req.path == "/jobs" then
    return kv.list({ prefix = "job:" })
  end
  return http.response(404, "not found")
end)

queue.on_message("jobs", function(message)
  kv.put("job:" .. message.id, message:body())
end)
`;
const owner = (share: boolean) => ({
  apis: ["neocloud:http", "neocloud:kv", "neocloud:sql", "neocloud:queue"],
  files: { "main.luau": ownerCode },
  queues: { jobs: { share: ["binder"] } },
  resources: {
    kv: { registry: share ? { share: "*" } : {}, catalog: { share: ["binder"], access: "read" } },
    sql: { ledger: { share: "*", access: "read" } },
  },
  bindings: { REGISTRY: { kv: "registry" }, CATALOG: { kv: "catalog" }, LEDGER: { sql: "ledger" } },
});

// the binder registers itself at load, and tries everything it was and wasn't given
const binderCode = `
local http = require("neocloud:http")
local kv = require("neocloud:kv")
local sql = require("neocloud:sql")
local queue = require("neocloud:queue")

http.on_request(function(req)
  local ok, result = pcall(function()
    if req.path == "/register" then
      kv.bind("REGISTRY"):put("binder", { title = "Binder", url = "/apps/binder/" })
      return "registered"
    elseif req.path == "/catalog" then
      return kv.bind("CATALOG"):get("featured")
    elseif req.path == "/catalog-write" then
      kv.bind("CATALOG"):put("featured", "mine")
      return "wrote"
    elseif req.path == "/ledger" then
      return sql.bind("LEDGER"):query("SELECT sum(amount)::int AS total FROM entries")
    elseif req.path == "/ledger-write" then
      sql.bind("LEDGER"):exec("DELETE FROM entries")
      return "deleted"
    elseif req.path == "/ledger-sneaky" then
      return sql.bind("LEDGER"):query("SELECT nextval('entries_id_seq') AS id")
    elseif req.path == "/ledger-toggle" then
      return sql.bind("LEDGER"):query("SELECT set_config('transaction_read_only', 'off', true), nextval('entries_id_seq') AS id")
    elseif req.path == "/send" then
      return { id = queue.bind("JOBS"):send({ from = "binder" }) }
    elseif req.path == "/unbound" then
      return kv.bind("NOPE"):get("x")
    elseif req.path == "/wrong-kind" then
      return kv.bind("JOBS"):get("x")
    end
    return "?"
  end)
  if ok then return result end
  return http.response(403, { error = tostring(result) })
end)
`;
const binder = {
  apis: ["neocloud:http", "neocloud:kv", "neocloud:sql", "neocloud:queue"],
  files: { "main.luau": binderCode },
  bindings: {
    REGISTRY: { kv: "owner/registry" },
    CATALOG: { kv: "owner/catalog" },
    LEDGER: { sql: "owner/ledger" },
    JOBS: { queue: "owner/jobs" },
  },
};

// an app whose SQL tries to get out of its role: it must stay in its own schema, as itself, in exec and in batch
const proberCode = `
local http = require("neocloud:http")
local sql = require("neocloud:sql")

local attacks = {
  "SET ROLE postgres",
  "SET ROLE nc_app_owner",
  "SET SESSION AUTHORIZATION postgres",
  "SELECT * FROM public.secrets",
  "SELECT * FROM public.apps",
  'SELECT * FROM "nc_app_owner.ledger".entries',
  "CREATE TABLE public.leak (v text)",
}

http.on_request(function(req)
  if req.path == "/seed" then
    sql.exec("CREATE TABLE IF NOT EXISTS mine (v text)")
    sql.exec("INSERT INTO mine VALUES ('prober')")
    return { seeded = true }
  elseif req.path == "/who" then
    return sql.batch({ { sql = "RESET ROLE" }, { sql = "SELECT current_user::text AS who, session_user::text AS session", rows = true } })
  elseif req.path == "/attacks" then
    local out = {}
    for _, attack in ipairs(attacks) do
      local ok_exec = pcall(function() sql.exec(attack) end)
      local ok_batch = pcall(function() sql.batch({ { sql = "RESET ROLE" }, { sql = attack } }) end)
      local ok_query = pcall(function() return sql.query(attack) end)
      table.insert(out, { sql = attack, exec = ok_exec, batch = ok_batch, query = ok_query })
    end
    return out
  elseif req.path == "/mine" then
    return sql.query("SELECT count(*)::int AS n FROM mine")
  end
  return http.response(404, "not found")
end)
`;

try {
  if (!(await until(async () => ((await call("/api/healthz")).status === 200 ? true : undefined), 90_000))) throw new Error(`the node didn't start:\n${log}`);

  const optional = await deploy("loner", { apis: ["neocloud:http", "neocloud:kv"], files: { "main.luau": `
local http = require("neocloud:http")
local kv = require("neocloud:kv")
http.on_request(function()
  local ok, problem = pcall(function() kv.bind("APPS"):put("loner", { title = "Loner" }) end)
  return { ok = ok, problem = tostring(problem) }
end)` }, bindings: { APPS: { kv: "owner/registry", optional: true } } });
  check("an optional binding to an app that isn't deployed doesn't refuse the deploy", optional.status === 201, optional.data);
  const lonely = await call("/apps/loner/");
  check("…and fails only when used, with the reason", lonely.data?.ok === false && /owner isn't deployed/.test(lonely.data?.problem), lonely.data);
  const early = await deploy("binder", binder);
  check("a binding to an app that isn't deployed refuses the deploy", early.status === 400 && /binding \w+: owner isn't deployed/.test(early.data.error), early.data);
  const ownerDeployed = await deploy("owner", owner(true));
  check("an owner declaring resources and binding its own deploys", ownerDeployed.status === 201, ownerDeployed.data);
  check("…and seeds its own read-only-shared catalog and ledger with full access", (await call("/apps/owner/seed")).data?.seeded === true);
  const binderDeployed = await deploy("binder", binder);
  check("a binder whose every binding is shared with it deploys", binderDeployed.status === 201, binderDeployed.data);

  const registered = await call("/apps/binder/register");
  const listed = await call("/apps/owner/registry");
  check("the binder writes into the owner's shared namespace; the owner reads it", registered.data === "registered" && listed.data?.[0]?.key === "binder" && listed.data?.[0]?.value?.title === "Binder", { registered: registered.data, listed: listed.data });
  check("a read-only binding reads", (await call("/apps/binder/catalog")).data?.app === "notes");
  const readOnly = await call("/apps/binder/catalog-write");
  check("…and can't write", readOnly.status === 403 && /read-only/.test(readOnly.data.error), readOnly.data);
  check("a read-only SQL binding queries the owner's database", (await call("/apps/binder/ledger")).data?.[0]?.total === 42);
  const ledgerWrite = await call("/apps/binder/ledger-write");
  check("…can't exec", ledgerWrite.status === 403 && /read-only/.test(ledgerWrite.data.error), ledgerWrite.data);
  const sneaky = await call("/apps/binder/ledger-sneaky");
  check("…and a write hidden in a query is refused by Postgres", sneaky.status === 403 && /read-only transaction/.test(sneaky.data.error) && (await call("/apps/binder/ledger")).data?.[0]?.total === 42, sneaky.data);
  const sent = await call("/apps/binder/send");
  const consumed = await until(async () => {
    const jobs = (await call("/apps/owner/jobs")).data;
    return Array.isArray(jobs) && jobs.length > 0 ? jobs : undefined;
  }, 10_000);
  check("a binder sends to the owner's shared queue; the owner consumes it", typeof sent.data?.id === "number" && consumed?.[0]?.value?.from === "binder", consumed);
  const unbound = await call("/apps/binder/unbound");
  check("an undeclared binding says to declare it", unbound.status === 403 && /no binding NOPE/.test(unbound.data.error), unbound.data);
  const wrongKind = await call("/apps/binder/wrong-kind");
  check("a binding opened as the wrong kind says what it is", wrongKind.status === 403 && /is a queue, not a KV namespace/.test(wrongKind.data.error), wrongKind.data);

  const outsider = await deploy("outsider", { files: { "main.luau": "return nil" }, bindings: { CATALOG: { kv: "owner/catalog" } } });
  check("an app the owner doesn't share with is refused at deploy", outsider.status === 400 && /owner doesn't share its KV namespace catalog with outsider/.test(outsider.data.error), outsider.data);
  const missing = await deploy("outsider", { files: { "main.luau": "return nil" }, bindings: { X: { sql: "owner/nothing" } } });
  check("a binding to a resource the owner hasn't got is refused", missing.status === 400 && /owner has no SQL database nothing/.test(missing.data.error), missing.data);
  const notQueue = await deploy("outsider", { files: { "main.luau": "return nil" }, bindings: { X: { queue: "owner/jobs" } } });
  check("a queue shared with named apps refuses the others", notQueue.status === 400 && /doesn't share its queue jobs/.test(notQueue.data.error), notQueue.data);


  // the SQL sandbox: no statement an app sends can regain the platform's privileges or reach another app's schema
  const proberDeployed = await deploy("prober", { apis: ["neocloud:http", "neocloud:sql"], files: { "main.luau": proberCode } });
  check("an app that probes its SQL role deploys", proberDeployed.status === 201, proberDeployed.data);
  check("…and seeds its own database", (await call("/apps/prober/seed")).data?.seeded === true);
  const who = await call("/apps/prober/who");
  check("after RESET ROLE in a batch the app is still only itself, not the platform", JSON.stringify(who.data).includes('"who":"nc_app_prober"') && JSON.stringify(who.data).includes('"session":"nc_app_prober"') && !/postgres/.test(JSON.stringify(who.data)), who.data);
  const attacks = (await call("/apps/prober/attacks")).data;
  check("every attempt to change role, take another identity or read platform and other apps' tables is refused, in exec, batch and query",
    Array.isArray(attacks) && attacks.length === 7 && attacks.every((a: any) => a.exec === false && a.batch === false && a.query === false),
    Array.isArray(attacks) ? attacks.filter((a: any) => a.exec || a.batch || a.query) : attacks);
  check("…and its own data is untouched by them", (await call("/apps/prober/mine")).data?.[0]?.n === 1);
  const toggled = await call("/apps/binder/ledger-toggle");
  check("a read-only binding can't switch read-write back on", toggled.status === 403 && (await call("/apps/binder/ledger")).data?.[0]?.total === 42, toggled.data);

  // revoke: the owner stops sharing its registry; the binder, loaded on this node, reloads at once
  const revoked = await deploy("owner", owner(false));
  check("the owner can stop sharing", revoked.status === 201, revoked.data);
  const afterRevoke = await until(async () => {
    const r = await call("/apps/binder/register");
    return r.status === 403 ? r.data : undefined;
  }, 10_000);
  check("…and the binder loses the binding at once, with the reason", /owner doesn't share its KV namespace registry with binder/.test(afterRevoke?.error ?? ""), afterRevoke);
  check("…while its other bindings keep working", (await call("/apps/binder/catalog")).data?.app === "notes");
  const logs = (await call("/api/apps/binder/logs?level=warn")).data.lines ?? [];
  check("the binder's log says which binding stopped resolving", logs.some((l: any) => /binding REGISTRY can't be used/.test(l.message)), logs.map((l: any) => l.message));
} catch (error) {
  check("the run finished", false, String(error));
} finally {
  node.kill("SIGTERM");
  await sleep(500);
  rmSync(work, { recursive: true, force: true });
}
console.log(failures === 0 ? "\nall binding checks pass" : `\n${failures} binding check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
