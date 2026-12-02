/**
 * Zero-trust module grants end to end: an app VM can `require` only the modules it declares and has been granted.
 * An undeclared require fails with the way out; a declared but ungranted module is pending and fails; granting
 * hot-reloads the app, revoking removes the module at once; a module NeoCloud never offers is refused at deploy; and
 * an app that predates grants is granted what its code requires when a node first meets its store (the migration).
 * Self-contained: it starts its own node (embedded Postgres in a temporary directory).
 *
 *   cargo build -p neocloud && bun crates/neocloud/scripts/grants.ts
 */
import { SQL } from "bun";
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const here = import.meta.dir;
const binary = process.env.NEOCLOUD_BIN ?? join(here, "../../../target/debug/neocloud");
const work = mkdtempSync(join(tmpdir(), "neocloud-grants-"));
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
let failures = 0;
function check(label: string, ok: boolean, detail?: unknown) {
  console.log(`${ok ? "✓" : "✗"} ${label}${detail === undefined ? "" : `  ${typeof detail === "string" ? detail : JSON.stringify(detail)}`}`);
  if (!ok) failures++;
}
const same = (a: unknown, b: string[]) => JSON.stringify([...(Array.isArray(a) ? a : [])].sort()) === JSON.stringify([...b].sort());

const port = 20000 + Math.floor(Math.random() * 20000);
const base = `http://127.0.0.1:${port}`;
const dataDir = join(work, "node");
let node: ReturnType<typeof spawn>;
let log = "";
function start() {
  node = spawn(binary, ["serve", "--listen", `127.0.0.1:${port}`, "--node", "grants-test", "--data-dir", dataDir], { stdio: ["ignore", "ignore", "pipe"] });
  node.stderr?.on("data", (chunk) => (log += chunk));
}
async function stop() {
  const exited = new Promise((r) => node.once("exit", r));
  node.kill("SIGTERM");
  await exited;
}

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
const deploy = (app: string, bundle: Record<string, unknown>) => call(`/api/apps/${app}/deployments`, { method: "POST", json: bundle });
const grants = async (app: string) => (await call(`/api/apps/${app}/grants`)).data;
async function until<T>(what: () => Promise<T | undefined>, ms: number): Promise<T | undefined> {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const value = await what().catch(() => undefined);
    if (value !== undefined) return value;
    await sleep(250);
  }
  return undefined;
}
const healthy = () => until(async () => ((await call("/api/healthz")).status === 200 ? true : undefined), 90_000);

// an app that tries a module it was never given, at load, and reports what happened: pure Luau needs no grant
const probeCode = `
local http = require("neocloud:http")
local ok, err = pcall(require, "std:time")
local never, why = pcall(require, "lib:compile")
http.on_request(function()
  return { time = ok, err = tostring(err), never = never, why = tostring(why), sum = 20 + 22 }
end)`;
// an app that can't even register its handler without the modules it needs
const needyCode = `
local http = require("neocloud:http")
local kv = require("neocloud:kv")
http.on_request(function() kv.put("seen", 1); return { ok = true } end)`;

async function run() {
  // ---- an undeclared require fails with the way out ----
  const probe = await deploy("probe", { files: { "main.luau": probeCode }, apis: ["neocloud:http"], grant_declared: true });
  check("an app declaring only neocloud:http deploys with it granted and nothing pending", probe.status === 201 && same(probe.data.granted, ["neocloud:http"]) && same(probe.data.pending, []), probe.data);
  const first = (await call("/apps/probe/")).data;
  check("it serves, and pure Luau needs no grant", first.sum === 42, first);
  check("requiring a module it never declared fails with the way out", first.time === false && first.err.includes(`std:time isn't granted to probe: declare it in neocloud.json "apis" and grant it (console: Environment)`), first.err);
  check("a module NeoCloud never offers is just unknown", first.never === false && /not found/.test(first.why) && !/granted/.test(first.why), first.why);

  // ---- declared but ungranted: pending, and it fails ----
  const needy = await deploy("needy", { files: { "main.luau": needyCode }, apis: ["neocloud:http", "neocloud:kv"] });
  check("a deploy without grants goes live, and reports what it declares but isn't granted as pending", needy.status === 201 && same(needy.data.granted, []) && same(needy.data.pending, ["neocloud:http", "neocloud:kv"]), needy.data);
  const refused = await call("/apps/needy/");
  check("…and the app can't run", refused.status >= 500 || refused.status === 404, refused);
  const refusal = await until(async () => {
    const lines: any[] = (await call("/api/apps/needy/logs?level=error&limit=20")).data.lines ?? [];
    return lines.find((l) => /neocloud:http isn't granted to needy/.test(l.message));
  }, 5_000);
  check("its log says which module isn't granted", refusal !== undefined, refusal);
  const view = await grants("needy");
  check("the grants view lists granted, declared and pending", same(view.granted, []) && same(view.declared, ["neocloud:http", "neocloud:kv"]) && same(view.pending, ["neocloud:http", "neocloud:kv"]), { granted: view.granted, declared: view.declared, pending: view.pending });
  const http = view.offered?.find((o: any) => o.module === "neocloud:http");
  const json = view.offered?.find((o: any) => o.module === "lib:json");
  check("…and every offered module with its kind and a summary", view.offered?.length === 44 && http?.kind === "platform" && json?.kind === "lib" && typeof json?.summary === "string" && view.offered?.some((o: any) => o.kind === "std") && view.offered?.some((o: any) => o.kind === "vnd") && !view.offered?.some((o: any) => o.module === "lib:compile"), { count: view.offered?.length, http, json });

  // ---- granting ----
  const granted = await call("/api/apps/needy/grants/neocloud:http", { method: "POST" });
  check("granting one module answers the new view", granted.status === 200 && same(granted.data.granted, ["neocloud:http"]) && same(granted.data.pending, ["neocloud:kv"]), granted.data);
  check("…which isn't enough while it still needs neocloud:kv", (await call("/apps/needy/")).status !== 200);
  const both = await call("/api/apps/needy/grants", { method: "POST", json: { modules: ["neocloud:kv"], by: "cli" } });
  check("granting the rest (several at once) clears pending", both.status === 200 && same(both.data.pending, []) && same(both.data.granted, ["neocloud:http", "neocloud:kv"]), both.data);
  const serving = await until(async () => ((await call("/apps/needy/")).data?.ok === true ? true : undefined), 10_000);
  check("the app now runs", serving === true);

  // ---- hot reload on a loaded app ----
  const timeGranted = await call("/api/apps/probe/grants/std:time", { method: "POST" });
  const reloaded = await until(async () => {
    const r = (await call("/apps/probe/")).data;
    return r.time === true ? r : undefined;
  }, 10_000);
  check("granting a module to a loaded app reloads its VMs: it can require it now", timeGranted.status === 200 && reloaded?.time === true, reloaded ?? timeGranted.data);
  const taken = await call("/api/apps/probe/grants/std:time", { method: "DELETE" });
  const lost = await until(async () => {
    const r = (await call("/apps/probe/")).data;
    return r.time === false ? r : undefined;
  }, 10_000);
  check("revoking it removes the module at once", taken.status === 200 && !taken.data.granted.includes("std:time") && lost?.err?.includes("std:time isn't granted to probe"), lost ?? taken.data);

  // revoking what an app can't load without: the old VMs go, they don't keep serving with the module
  const revoked = await call("/api/apps/needy/grants/neocloud:kv", { method: "DELETE" });
  const stopped = await until(async () => ((await call("/apps/needy/")).status !== 200 ? true : undefined), 10_000);
  check("revoking a module a loaded app can't start without stops it serving (the old VMs don't linger)", revoked.status === 200 && stopped === true, revoked.data);

  // ---- replacing, and the rules ----
  const replaced = await call("/api/apps/needy/grants", { method: "PUT", json: { modules: ["neocloud:http", "neocloud:kv", "lib:json"] } });
  check("PUT replaces the grants", replaced.status === 200 && same(replaced.data.granted, ["neocloud:http", "neocloud:kv", "lib:json"]), replaced.data);
  const emptied = await call("/api/apps/needy/grants", { method: "PUT", json: { modules: [] } });
  check("…including with none", emptied.status === 200 && same(emptied.data.granted, []), emptied.data);
  const stranger = await call("/api/apps/needy/grants/lib:compile", { method: "POST" });
  check("a module NeoCloud never offers can't be granted", stranger.status === 400 && /`lib:compile`/.test(stranger.data.error), stranger.data);
  const bad = await call("/api/apps/needy/grants", { method: "POST", json: { modules: ["neocloud:kv"], by: "someone" } });
  check("who is granting must be console, cli or dev", bad.status === 400, bad.data);
  check("an app that doesn't exist has no grants", (await call("/api/apps/ghost/grants")).status === 404 && (await call("/api/apps/ghost/grants/neocloud:kv", { method: "POST" })).status === 404);

  // ---- declaring ----
  const unknown = await deploy("unknown", { files: { "main.luau": "return nil" }, apis: ["neocloud:http", "lib:compile", "std:fs"] });
  check("declaring a module NeoCloud never offers refuses the deploy, naming it", unknown.status === 400 && /`lib:compile`/.test(unknown.data.error) && /`std:fs`/.test(unknown.data.error), unknown.data);
  const twice = await deploy("unknown", { files: { "main.luau": "return nil" }, apis: ["lib:json", "lib:json"] });
  check("declaring a module twice is refused", twice.status === 400 && /listed twice/.test(twice.data.error), twice.data);
  const badGrant = await deploy("unknown", { files: { "main.luau": "return nil" }, grant: ["lib:compile"] });
  check("granting a module that isn't offered with a deploy is refused", badGrant.status === 400 && /`lib:compile`/.test(badGrant.data.error), badGrant.data);
  const explicit = await deploy("explicit", { files: { "main.luau": 'require("neocloud:http").on_request(function() return "hi" end)' }, grant: ["neocloud:http"] });
  check("a deploy can grant a list of modules without declaring them", explicit.status === 201 && same(explicit.data.granted, ["neocloud:http"]) && (await call("/apps/explicit/")).data === "hi", explicit.data);
  const mcp = async (name: string, args: unknown) => JSON.parse((await call("/mcp", { method: "POST", json: { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } } })).data?.result?.content?.[0]?.text ?? "{}");
  await mcp("grant_module", { app: "explicit", module: "std:time" });
  check("MCP's grant_module and list_grants", same((await mcp("list_grants", { app: "explicit" })).granted, ["neocloud:http", "std:time"]));
  await mcp("revoke_module", { app: "explicit", module: "std:time" });
  check("MCP's revoke_module", same((await mcp("list_grants", { app: "explicit" })).granted, ["neocloud:http"]));

  // ---- the migration: an app that predates grants is granted what its code requires ----
  const legacy = await deploy("legacy", {
    files: { "main.luau": 'local http = require("neocloud:http")\nlocal json = require(\'lib:json\')\nhttp.on_request(function() return json.object() end)', "lib/other.luau": 'local x = require("std:time")' },
  });
  check("an app deployed with no grants and no apis can't run (a bundle from before grants, as far as the platform can tell)", legacy.status === 201 && same(legacy.data.granted, []) && (await call("/apps/legacy/")).status !== 200, legacy.data);
  const password = readFileSync(join(dataDir, "postgres.password"), "utf8").trim();
  const pgPort = readFileSync(join(dataDir, "postgres", "postmaster.pid"), "utf8").split("\n")[3]?.trim();
  const sql = new SQL(`postgres://postgres:${password}@127.0.0.1:${pgPort}/neocloud`);
  // forget that the migration ran, as if the store had never met this version
  await sql`DELETE FROM platform_settings WHERE name = 'zero_trust_migrated'`;
  await sql`DELETE FROM app_grants WHERE app = 'legacy'`;
  await sql.close();
  await stop();
  start();
  if (!(await healthy())) throw new Error(`the node didn't restart:\n${log}`);
  const migrated = await grants("legacy");
  check("a node meeting the store grants an already deployed app the modules its .luau files require", same(migrated.granted, ["neocloud:http", "lib:json", "std:time"]), migrated.granted);
  const running = await until(async () => ((await call("/apps/legacy/")).status === 200 ? true : undefined), 10_000);
  check("…so it runs as before", running === true);
}

try {
  start();
  if (!(await healthy())) throw new Error(`the node didn't start:\n${log}`);
  await run();
} catch (error) {
  check("the run finished", false, String(error));
} finally {
  node.kill("SIGTERM");
  await sleep(500);
  rmSync(work, { recursive: true, force: true });
}
console.log(failures === 0 ? "\nall grant checks pass" : `\n${failures} grant check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
