/**
 * End-to-end proof of the NeoCloud core concepts against the compose fleet (`--scale node=3`).
 *
 *   docker compose -f crates/neocloud/compose.yaml up -d --build --wait --scale node=3
 *   bun crates/neocloud/scripts/poc.ts            # add --failover to also SIGKILL a node, --cron to wait for a tick
 */
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { deploy } from "./deploy.ts";

const api = process.env.NEOCLOUD_API ?? "http://127.0.0.1:3100";
const apps = process.env.NEOCLOUD_APPS ?? "http://127.0.0.1:8788";
const here = import.meta.dir;
const appDir = join(here, "../examples/hello");
const app = `hello-${Date.now().toString(36)}`;

let failures = 0;
function check(label: string, ok: boolean, detail?: unknown) {
  console.log(`${ok ? "✓" : "✗"} ${label}${detail === undefined ? "" : `  ${typeof detail === "string" ? detail : JSON.stringify(detail)}`}`);
  if (!ok) failures++;
}
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const auth = { authorization: `Bearer ${process.env.NEOCLOUD_TOKEN ?? "dev-token"}` };
// every request carries the control API's token (apps ignore it)
const fetch = (url: string, init: RequestInit = {}) => globalThis.fetch(url, { ...init, headers: { ...auth, ...(init.headers as Record<string, string>) } });
async function json(url: string, init?: RequestInit) {
  const response = await fetch(url, init);
  const text = await response.text();
  let body: any = text;
  try { body = JSON.parse(text); } catch { /* text */ }
  return { status: response.status, node: response.headers.get("x-neocloud-node"), revision: response.headers.get("x-neocloud-revision"), body };
}
async function until<T>(label: string, probe: () => Promise<T | false>, timeout = 15_000): Promise<T | false> {
  const started = Date.now();
  while (Date.now() - started < timeout) {
    const value = await probe().catch(() => false as const);
    if (value) return value;
    await sleep(250);
  }
  check(`${label} (timed out)`, false);
  return false;
}
const cluster = async () => (await json(`${api}/api/cluster`)).body as { nodes: { name: string; healthy: boolean; loaded: Record<string, any> }[] };

// 1. three healthy nodes, nothing loaded for this app
const before = await cluster();
check("three healthy nodes", before.nodes.filter((n) => n.healthy).length === 3, before.nodes.map((n) => n.name));
check("no node has the app loaded before its first request", before.nodes.every((n) => !n.loaded[app]));

// 2. deploy, then lazy loading on first touch
const v1 = await deploy(api, app, appDir, "v1");
check("deployed v1", Boolean(v1.revision), v1.revision);
const seen = new Map<string, any>();
for (let i = 0; i < 12 && seen.size < 3; i++) {
  const r = await json(`${apps}/apps/${app}/`);
  if (r.status === 200 && r.node) seen.set(r.node, r.body);
}
check("requests spread across all three nodes", seen.size === 3, [...seen.keys()]);
check("every node serves v1 with its variable", [...seen.values()].every((b) => b.version === "v1" && b.greeting === "hello from a variable"));
await sleep(5_500); // one heartbeat
const loadedNow = await cluster();
check(
  "each node loaded the app lazily from the store",
  loadedNow.nodes.every((n) => n.loaded[app]?.revision === v1.revision),
  loadedNow.nodes.map((n) => ({ node: n.name, from: n.loaded[app]?.loaded_from, ms: n.loaded[app]?.load_ms })),
);

// 3. static files and state in KV shared by every node
const asset = await json(`${apps}/apps/${app}/about.html`);
check("static file served from the revision", asset.status === 200 && String(asset.body).includes("<h1>hello</h1>"), asset.node);
const counts: number[] = [];
const counters = new Set<string>();
for (let i = 0; i < 6; i++) {
  const r = await json(`${apps}/apps/${app}/count`);
  counts.push(r.body.hits);
  counters.add(r.node ?? "");
}
check("KV counter is shared across nodes", counts.join(",") === "1,2,3,4,5,6" && counters.size > 1, { counts, nodes: [...counters] });
const ttl = await json(`${apps}/apps/${app}/cache`);
await sleep(2_500);
const expired = await json(`${api}/api/apps/${app}/kv?prefix=short`);
check("KV TTL expires entries", ttl.body.stored === "here" && expired.body.entries.length === 0);
const boom = await json(`${apps}/apps/${app}/boom`);
check("a handler error is a 500, the app keeps serving", boom.status === 500 && (await json(`${apps}/apps/${app}/`)).status === 200);

// 4. secrets: setting one rebuilds the app on every node that has it
await fetch(`${api}/api/apps/${app}/secrets/API_KEY`, { method: "PUT", headers: { "content-type": "application/json" }, body: JSON.stringify({ value: "s3cret" }) });
await until("secret visible on every node", async () => {
  const nodes = new Map<string, boolean>();
  for (let i = 0; i < 9; i++) {
    const r = await json(`${apps}/apps/${app}/`);
    nodes.set(r.node ?? "", r.body.has_secret);
  }
  return nodes.size === 3 && [...nodes.values()].every(Boolean);
});
check("secret applied on all nodes", true);

// 5. hot deploy: a new revision reaches every node that has the app loaded
const source = readFileSync(join(appDir, "main.luau"), "utf8").replace('local VERSION = "v1"', 'local VERSION = "v2"');
const files: Record<string, string> = { "main.luau": source, "public/about.html": readFileSync(join(appDir, "public/about.html"), "utf8") };
const started = Date.now();
const v2 = await json(`${api}/api/apps/${app}/deployments`, {
  method: "POST",
  headers: { "content-type": "application/json" },
  body: JSON.stringify({ label: "v2", files, ...JSON.parse(readFileSync(join(appDir, "neocloud.json"), "utf8")), grant_declared: true }),
});
const allV2 = await until("v2 on every node", async () => {
  const nodes = new Map<string, string>();
  for (let i = 0; i < 9; i++) {
    const r = await json(`${apps}/apps/${app}/`);
    nodes.set(r.node ?? "", r.body.version);
  }
  return nodes.size === 3 && [...nodes.values()].every((v) => v === "v2") ? Date.now() - started : false;
});
check("hot deploy reached all three nodes", Boolean(allV2), allV2 ? `${allV2} ms after the deploy call` : undefined);

// 6. rollback
await fetch(`${api}/api/apps/${app}/rollback`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ revision: v1.revision }) });
const back = await until("v1 again on every node", async () => {
  const versions = new Set<string>();
  for (let i = 0; i < 9; i++) versions.add((await json(`${apps}/apps/${app}/`)).body.version);
  return versions.size === 1 && versions.has("v1");
});
check("rollback reached every node", Boolean(back));
const history = await json(`${api}/api/apps/${app}/deployments`);
check("both revisions kept, v1 active", history.body.revisions.length === 2 && history.body.revisions.find((r: any) => r.active)?.id === v1.revision);

// 7. queues: delivery, retries, dead letters, redrive
await json(`${apps}/apps/${app}/jobs`, { method: "POST", body: "resize" });
await json(`${apps}/apps/${app}/jobs`, { method: "POST", body: "will-fail" });
const processed = await until("queue message processed", async () => {
  const r = await json(`${apps}/apps/${app}/jobs`);
  return r.body.done?.find((e: any) => e.key === "job:resize") ?? false;
});
check("queue message processed by a node", Boolean(processed), processed ? (processed as any).value : undefined);
const dead = await until("failing message dead-lettered after its retries", async () => {
  const r = await json(`${api}/api/apps/${app}/queues`);
  return r.body.dead_letters.find((d: any) => d.body.task === "will-fail") ?? false;
}, 20_000);
check("failing message dead-lettered after max_retries", Boolean(dead), dead ? { attempts: (dead as any).attempts, reason: (dead as any).reason } : undefined);
const redriven = await json(`${api}/api/apps/${app}/dead-letters/redrive`, { method: "POST" });
check("dead letters redriven", redriven.body.redriven >= 1, redriven.body);

// 8. failover: kill a node, traffic carries on
if (process.argv.includes("--failover")) {
  // replicas are named by container id; a node's name in the cluster is its container's hostname (the short id)
  const containers = spawnSync("docker", ["compose", "-f", join(here, "../compose.yaml"), "ps", "-q", "node"], { encoding: "utf8" }).stdout.trim().split("\n");
  const victimId = containers[0] ?? "";
  const victim = victimId.slice(0, 12);
  spawnSync("docker", ["kill", "-s", "SIGKILL", victimId], { stdio: "inherit" });
  const ok = await until("traffic served without the killed node", async () => {
    const nodes = new Set<string>();
    for (let i = 0; i < 9; i++) {
      const r = await json(`${apps}/apps/${app}/`);
      if (r.status !== 200) return false;
      nodes.add(r.node ?? "");
    }
    return !nodes.has(victim) && nodes.size === containers.length - 1;
  });
  check("a node killed, the others keep serving", Boolean(ok));
  const sent = await json(`${apps}/apps/${app}/jobs`, { method: "POST", body: "during-outage" });
  check("a message can be sent with a node down", sent.status === 202, sent.status);
  const handled = await until("queue keeps working during the outage", async () =>
    (await json(`${apps}/apps/${app}/jobs`)).body.done?.find((e: any) => e.key === "job:during-outage") ?? false);
  check("queue keeps working with a node down", Boolean(handled));
  spawnSync("docker", ["start", victimId], { stdio: "inherit" });
  await until("the node is back", async () => (await cluster()).nodes.find((n) => n.name === victim)?.healthy ?? false, 60_000);
}

// 9. cron: one run per minute across three nodes
if (process.argv.includes("--cron")) {
  const tick = await until("a cron tick", async () => {
    const r = await json(`${apps}/apps/${app}/jobs`);
    return r.body.ticks >= 1 ? r.body : false;
  }, 75_000);
  check("cron ran exactly once for its minute", Boolean(tick) && (tick as any).ticks === 1, tick ? (tick as any).last_tick : undefined);
}

console.log(failures === 0 ? "\nAll checks passed." : `\n${failures} check(s) failed.`);
process.exit(failures === 0 ? 0 : 1);
