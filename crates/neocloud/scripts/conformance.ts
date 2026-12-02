/**
 * Cache port conformance: run the command sequence (examples/conformance) and compare it with the recorded golden
 * output, which the Postgres adapter produced. Every adapter must match it exactly.
 *
 *   bun crates/neocloud/scripts/conformance.ts [--record]
 *
 * NEOCLOUD_API, NEOCLOUD_APPS and NEOCLOUD_TOKEN select the stack.
 */
import { deploy } from "./deploy.ts";
import { join } from "node:path";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

const api = process.env.NEOCLOUD_API ?? "http://127.0.0.1:3100";
const apps = process.env.NEOCLOUD_APPS ?? "http://127.0.0.1:8788";
const golden = join(import.meta.dir, "conformance.golden.json");
const headers: Record<string, string> = { authorization: `Bearer ${process.env.NEOCLOUD_TOKEN ?? "dev-token"}` };

const adapter = (await (await fetch(`${api}/api/platform`, { headers })).json()).adapters.cache;
await deploy(api, "conformance", join(import.meta.dir, "../examples/conformance"), "conformance");
await new Promise((r) => setTimeout(r, 1500));
const run = `c${Date.now().toString(36)}`;
const result = (await (await fetch(`${apps}/apps/conformance/?run=${run}`)).json()) as [string, unknown][];

if (process.argv.includes("--record")) {
  writeFileSync(golden, `${JSON.stringify(result, null, 2)}\n`);
  console.log(`recorded ${result.length} commands from the ${adapter} adapter`);
  process.exit(0);
}
if (!existsSync(golden)) throw new Error("no golden output: run with --record against the postgres adapter first");
const expected = JSON.parse(readFileSync(golden, "utf8")) as [string, unknown][];
let failures = 0;
for (let i = 0; i < expected.length; i++) {
  const [name, want] = expected[i]!;
  const got = result[i]?.[1];
  const same = JSON.stringify(want) === JSON.stringify(got);
  if (!same) {
    failures++;
    console.log(`✗ ${name}: expected ${JSON.stringify(want)}, ${adapter} gave ${JSON.stringify(got)}`);
  }
}
console.log(failures === 0 ? `✓ cache adapter "${adapter}" conforms (${expected.length} commands)` : `✗ ${failures} command(s) differ on "${adapter}"`);
process.exit(failures === 0 ? 0 : 1);
