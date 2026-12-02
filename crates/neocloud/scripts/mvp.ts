/**
 * MVP end-to-end checks against the compose stack (any adapter combination):
 * auth, sandbox and budgets, cache, SQL, logs, encrypted secrets, previews, MCP, Luau adapters, the embedded console,
 * project summaries and templates, and the Framework7 notes app.
 *
 *   docker compose -f crates/neocloud/compose.yaml up -d --build --wait
 *   bun crates/neocloud/scripts/mvp.ts
 *
 * Run `poc.ts` too for hot deploy, lazy loading, queues, cron and failover.
 */
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { deploy } from "./deploy.ts";

const api = process.env.NEOCLOUD_API ?? "http://127.0.0.1:3100";
const apps = process.env.NEOCLOUD_APPS ?? "http://127.0.0.1:8788";
const token = process.env.NEOCLOUD_TOKEN ?? "dev-token";
const here = import.meta.dir;
// how a node reaches the apps itself (the adapter's webhook target): the ingress in the cluster, itself when single
const internal = process.env.NEOCLOUD_INTERNAL ?? (process.env.NEOCLOUD_SINGLE === "1" ? "http://127.0.0.1:8080" : "http://ingress:8787");
const auth = { authorization: `Bearer ${token}` };
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
let failures = 0;
function check(label: string, ok: boolean, detail?: unknown) {
  console.log(`${ok ? "✓" : "✗"} ${label}${detail === undefined ? "" : `  ${typeof detail === "string" ? detail : JSON.stringify(detail)}`}`);
  if (!ok) failures++;
}
async function call(url: string, init: RequestInit & { json?: unknown } = {}) {
  const headers: Record<string, string> = { ...auth, ...(init.headers as Record<string, string>) };
  let body = init.body;
  if (init.json !== undefined) {
    headers["content-type"] = "application/json";
    body = JSON.stringify(init.json);
  }
  const response = await fetch(url, { ...init, headers, body });
  const text = await response.text();
  let data: any = text;
  try { data = JSON.parse(text); } catch { /* text */ }
  return { status: response.status, node: response.headers.get("x-neocloud-node"), data };
}
async function until<T>(label: string, probe: () => Promise<T | false>, timeout = 20_000): Promise<T | false> {
  const started = Date.now();
  while (Date.now() - started < timeout) {
    const value = await probe().catch(() => false as const);
    if (value) return value;
    await sleep(300);
  }
  check(`${label} (timed out)`, false);
  return false;
}
const mcp = async (name: string, args: Record<string, unknown>) => {
  const r = await call(`${api}/mcp`, { method: "POST", json: { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } } });
  const content = r.data?.result?.content?.[0]?.text;
  if (r.data?.result?.isError) throw new Error(content);
  return JSON.parse(content);
};

// discovery and auth
const unauthenticated = await fetch(`${api}/api/apps`);
check("the control API refuses requests without the token", unauthenticated.status === 401);
const platform = (await call(`${api}/api/platform`)).data;
check("platform discovery lists ports, adapters and limits", Boolean(platform.adapters?.cache && platform.limits?.call_budget_ms), platform.adapters);
check("secrets are encrypted and the API is guarded", platform.security?.secrets_encrypted === true && platform.security?.api_token === true);
const console_ = await fetch(`${api}/console/`);
check("the embedded console is served", console_.status === 200 && (await console_.text()).includes("<title>NeoCloud</title>"));

// deploy the platform example
const app = `mvp-${Date.now().toString(36)}`;
const v1 = await deploy(api, app, join(here, "../examples/platform"), "v1");
check("deployed the platform example", Boolean(v1.revision), v1.revision);
await sleep(500);

// sandbox and budgets
const fs = await call(`${apps}/apps/${app}/fs`);
check("std:fs is not offered to apps", fs.data.allowed === false && String(fs.data.error).includes("not found"));
const started = Date.now();
const spin = await call(`${apps}/apps/${app}/spin`);
const spun = Date.now() - started;
check("a runaway loop is stopped by the time budget", spin.status === 500 && String(spin.data.error).includes("time budget exceeded"), `${spun} ms`);
const memory = await call(`${apps}/apps/${app}/memory`);
check("an allocation past the VM's memory cap fails", memory.status === 500 && String(memory.data.error).includes("memory"));
check("the app keeps serving after both", (await call(`${apps}/apps/${app}/version`)).data.version === "v1");

// cache and SQL
const c1 = (await call(`${apps}/apps/${app}/cache`)).data;
const c2 = (await call(`${apps}/apps/${app}/cache`)).data;
check(`cache (${platform.adapters.cache}): strings, TTL, counters, hashes, sorted sets`, c1.greeting === "hello" && c1.ttl === 60 && c2.counter === c1.counter + 1 && c1.user.name === "Ada" && c1.top[0] === "grace" && c1.score === 20);
check("cache helpers: lock, rate limit, set nx", c1.locked === true && c1.locked_again === false && c2.remaining === c1.remaining - 1 && c2.set_nx === false);
const s1 = (await call(`${apps}/apps/${app}/sql`)).data;
check("SQL: own schema, RETURNING, atomic batch rolled back, platform tables invisible", s1.inserted?.id >= 1 && s1.batch_failed === true && s1.count === 1 && s1.can_see_platform === false, s1);
const runner = await call(`${api}/api/apps/${app}/sql`, { method: "POST", json: { sql: "select count(*)::int as n from notes" } });
check("the console's SQL runner sees the app's schema", runner.data.rows?.[0]?.n === 1);
const escape = await call(`${api}/api/apps/${app}/sql`, { method: "POST", json: { sql: "select * from public.secrets" } });
check("the SQL runner can't read platform tables", escape.status === 400);

// logs
await call(`${apps}/apps/${app}/log`);
const logs = await until("logs written", async () => {
  const r = await call(`${api}/api/apps/${app}/logs`);
  const lines = r.data.lines ?? [];
  return lines.some((l: any) => l.message.startsWith("printed from")) && lines.some((l: any) => l.message.includes("time budget exceeded")) ? lines : false;
});
check("prints, lib:log and handler errors reach the app's logs", Boolean(logs), logs ? (logs as any[]).length : undefined);

// secrets
await call(`${api}/api/apps/${app}/secrets/SIGNING_KEY`, { method: "PUT", json: { value: "very-secret-value" } });
// read the stored value straight from Postgres: the compose stack's `postgres` service, or psql inside a single
// node's container (its embedded server)
const single = process.env.NEOCLOUD_SINGLE === "1";
const query = `select value from secrets where app = '${app}'`;
const psql = single
  ? ["compose", "-f", join(here, "../compose.single.yaml"), "exec", "-T", "node", "sh", "-c",
     `PGPASSWORD=$(cat /var/lib/neocloud/postgres.password) $(ls -d /var/lib/neocloud/postgres-server/*/bin | head -1)/psql -h 127.0.0.1 -p $(sed -n 4p /var/lib/neocloud/postgres/postmaster.pid) -U postgres -d neocloud -tAc "${query}"`]
  : ["compose", "-f", join(here, "../compose.yaml"), "exec", "-T", "postgres", "psql", "-U", "neocloud", "-tAc", query];
const stored = spawnSync("docker", psql, { encoding: "utf8" }).stdout.trim();
if (stored) {
  check("secrets are stored encrypted", stored.startsWith("v1:") && !stored.includes("very-secret-value"), stored.slice(0, 20));
} else {
  console.log("– secrets at rest: could not read the database directly here (skipped)");
}

// previews
const platformApis = JSON.parse(readFileSync(join(here, "../examples/platform/neocloud.json"), "utf8")).apis;
const v2files = { "main.luau": readFileSync(join(here, "../examples/platform/main.luau"), "utf8").replace('version = "v1"', 'version = "v2"') };
const v2 = (await call(`${api}/api/apps/${app}/deployments`, { method: "POST", json: { label: "v2", files: v2files, apis: platformApis, grant_declared: true } })).data;
await call(`${api}/api/apps/${app}/rollback`, { method: "POST", json: { revision: v1.revision } });
await until("v1 active again", async () => (await call(`${apps}/apps/${app}/version`)).data.version === "v1");
const byPath = (await call(`${apps}/apps/${app}@${v2.revision}/version`)).data;
const byHost = (await call(`${apps}/version`, { headers: { host: `${v2.revision}.${app}.localhost` } })).data;
check("a preview serves a non-active revision by path and by host", byPath.version === "v2" && byHost.version === "v2" && (await call(`${apps}/apps/${app}/version`)).data.version === "v1");

// MCP
const tools = (await call(`${api}/mcp`, { method: "POST", json: { jsonrpc: "2.0", id: 1, method: "tools/list" } })).data.result.tools.map((t: any) => t.name);
check("MCP lists the management tools", ["deploy_app", "rollback_app", "invoke_app", "read_logs", "sql", "set_secret"].every((t) => tools.includes(t)), tools.length);
const invoked = await mcp("invoke_app", { app, path: "/version" });
const viaMcp = await mcp("sql", { app, sql: "select count(*)::int as n from notes" });
check("MCP invokes the app and runs SQL", JSON.parse(invoked.body).version === "v1" && viaMcp.rows[0].n === 1);

// Luau telemetry adapter
{
  const collector = `collector-${Date.now().toString(36)}`;
  await deploy(api, collector, join(here, "../examples/collector"), "collector");
  const source = readFileSync(join(here, "../adapters/webhook.luau"), "utf8");
  const broken = await call(`${api}/api/adapters`, { method: "POST", json: { name: "broken", port: "telemetry", source: "return 42" } });
  check("an adapter that exports nothing is refused at install", broken.status === 400);
  const installed = await call(`${api}/api/adapters`, {
    method: "POST",
    json: { name: `webhook-${collector}`, port: "telemetry", source, config: { url: `${internal}/apps/${collector}/ingest`, exclude_apps: [collector] }, grants: [new URL(internal).host] },
  });
  check("a Luau telemetry adapter installs", installed.status === 201, installed.data.sha256?.slice(0, 12));
  await sleep(2_000);
  await call(`${apps}/apps/${app}/log`);
  const received = await until("telemetry delivered through the Luau adapter", async () => {
    const r = await call(`${apps}/apps/${collector}/`);
    return r.data.received > 0 ? r.data : false;
  }, 30_000);
  check("the adapter delivered app logs to its granted endpoint", Boolean(received), received ? (received as any).last?.message : undefined);
  const ungranted = await call(`${api}/api/adapters`, {
    method: "POST",
    json: { name: `ungranted-${collector}`, port: "telemetry", source, config: { url: "http://example.com/x", exclude_apps: [collector] }, grants: [] },
  });
  check("an adapter without grants installs (it is refused at request time)", ungranted.status === 201);
  await call(`${api}/api/adapters/webhook-${collector}`, { method: "DELETE" });
  await call(`${api}/api/adapters/ungranted-${collector}`, { method: "DELETE" });
}

// reference-first: a JSON body is echoed back from one Rust-held document
const echoed = await call(`${apps}/apps/${app}/echo`, { method: "POST", json: { nested: { list: [1, 2, 3] }, ok: true } });
check("a JSON request body round-trips through a lib:json handle", echoed.data?.nested?.list?.[2] === 3 && echoed.data.ok === true);

// project summaries, templates, the notes app
{
  const projects = (await call(`${api}/api/projects`)).data.projects as any[];
  check("project summaries list every app with what it holds", projects.some((p) => p.name === app && p.tables >= 1 && p.modules >= 1));
  const templates = (await call(`${api}/api/templates`)).data.templates as string[];
  check("the binary carries its app templates", ["hello", "notes"].every((t) => templates.includes(t)), templates);
  const notes = `notes-${Date.now().toString(36)}`;
  const created = await call(`${api}/api/apps/${notes}/init`, { method: "POST", json: { template: "notes" } });
  check("an app is created from the notes template", created.status === 201, created.data.revision);
  const again = await call(`${api}/api/apps/${notes}/init`, { method: "POST", json: { template: "notes" } });
  check("a template never overwrites an existing app", again.status === 409);
  const page = await fetch(`${apps}/apps/${notes}/`);
  check("the Framework7 window is served from public/", page.ok && (await page.text()).includes("framework7"));
  const board = (await call(`${apps}/apps/${notes}/api/board`)).data;
  check("the notes board is seeded once, with folders and pinned notes", board.folders?.length === 3 && board.notes?.some((n: any) => n.pinned), `${board.notes?.length} notes`);
  const note = (await call(`${apps}/apps/${notes}/api/notes`, { method: "POST", json: { folder: board.folders[1].id } })).data;
  const saved = (await call(`${apps}/apps/${notes}/api/notes/${note.id}`, { method: "PUT", json: { text: "Café list 👩‍👩‍👧\nsecond line" } })).data;
  const found = (await call(`${apps}/apps/${notes}/api/search?q=${encodeURIComponent("CAFÉ list")}`)).data;
  check("notes save, and search finds every word in any case", saved.text?.startsWith("Café") && found.ids?.includes(note.id));
  const tooLong = await call(`${apps}/apps/${notes}/api/notes/${note.id}`, { method: "PUT", json: { text: "👩‍👩‍👧".repeat(20_001) } });
  const atLimit = await call(`${apps}/apps/${notes}/api/notes/${note.id}`, { method: "PUT", json: { text: "👩‍👩‍👧".repeat(20_000) } });
  check("the 20,000-character limit counts what a person sees (graphemes)", tooLong.status === 400 && atLimit.status === 200);
  const trashed = (await call(`${apps}/apps/${notes}/api/notes/${note.id}/trash`, { method: "POST" })).data;
  const locked = await call(`${apps}/apps/${notes}/api/notes/${note.id}`, { method: "PUT", json: { text: "x" } });
  check("a deleted note can't be changed until it is recovered", trashed.deleted > 0 && locked.status === 409);
  const agent = (await call(`${apps}/apps/${notes}/api/agent/notes?folder=work`)).data;
  const appended = await call(`${apps}/apps/${notes}/api/agent/notes/${agent.notes[0].id}/append`, { method: "POST", json: { text: "- from an agent" } });
  check("agents list by folder and append", agent.notes.length > 0 && appended.status === 200 && /^\d{4}-\d\d-\d\dT/.test(agent.notes[0].edited));
}

console.log(failures === 0 ? "\nAll MVP checks passed." : `\n${failures} check(s) failed.`);
process.exit(failures === 0 ? 0 : 1);
