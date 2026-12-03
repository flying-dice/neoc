/**
 * Deploy a NeoCloud app directory: every .luau file and everything under public/, plus optional neocloud.json
 * (vars, crons, queues, entry).
 *
 *   bun crates/neocloud/scripts/deploy.ts <app> <dir> [label]
 */
import { readdirSync, readFileSync, statSync, existsSync } from "node:fs";
import { join, relative } from "node:path";

export async function deploy(api: string, app: string, dir: string, label = "deploy", overrides: Record<string, unknown> = {}) {
  const files: Record<string, string> = {};
  const walk = (folder: string) => {
    for (const name of readdirSync(folder)) {
      const path = join(folder, name);
      if (statSync(path).isDirectory()) walk(path);
      else if (name !== "neocloud.json") files[relative(dir, path)] = readFileSync(path, "utf8");
    }
  };
  walk(dir);
  const settings = existsSync(join(dir, "neocloud.json")) ? JSON.parse(readFileSync(join(dir, "neocloud.json"), "utf8")) : {};
  const response = await fetch(`${api}/api/apps/${app}/deployments`, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: `Bearer ${process.env.NEOCLOUD_TOKEN ?? "dev-token"}` },
    // zero trust: an app declares the modules it requires in neocloud.json's "apis"; deploying it here grants them
    body: JSON.stringify({ label, files, ...settings, grant_declared: true, ...overrides }),
  });
  const body = await response.json();
  if (!response.ok) throw new Error(`deploy ${app}: ${response.status} ${JSON.stringify(body)}`);
  return body as { revision: string };
}

if (import.meta.main) {
  const [app, dir, label] = process.argv.slice(2);
  if (!app || !dir) {
    console.error("usage: bun deploy.ts <app> <dir> [label]");
    process.exit(2);
  }
  const api = process.env.NEOCLOUD_API ?? "http://127.0.0.1:3100";
  const { revision } = await deploy(api, app, dir, label);
  console.log(`deployed ${app} as ${revision}`);
}
