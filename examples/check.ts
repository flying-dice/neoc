/**
 * Keeps the examples honest: builds the two Rust examples with cargo (neoc never runs cargo, this script does), runs each
 * neoc example, packs hash-tool with `neoc compile`, and runs neocloud-demo on a scratch NeoCloud node.
 *
 *   cargo build -p neoc -p neocloud && bun examples/check.ts
 *
 * The node listens on 127.0.0.1:18540 and keeps its data in a temporary directory.
 */
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const root = join(import.meta.dir, "..");
const target = join(root, "target/debug");
const neoc = process.env.NEOC_BIN ?? join(target, "neoc");
const neocloud = process.env.NEOCLOUD_BIN ?? join(target, "neocloud");
const ex = (name: string) => join(import.meta.dir, name);
const extension = process.platform === "darwin" ? "dylib" : "so";
const work = mkdtempSync(join(tmpdir(), "neoc-examples-"));
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
let failures = 0;
function check(label: string, ok: boolean, detail?: unknown) {
  console.log(`${ok ? "✓" : "✗"} ${label}${ok || detail === undefined ? "" : `\n    ${typeof detail === "string" ? detail : JSON.stringify(detail)}`}`);
  if (!ok) failures++;
}
function run(cmd: string, args: string[], cwd: string, env: Record<string, string> = {}) {
  const done = spawnSync(cmd, args, { cwd, encoding: "utf8", env: { ...process.env, ...env } });
  return { ok: done.status === 0, out: `${done.stdout}${done.stderr}`.trim() };
}

// ---- cargo builds the Rust examples ----
// cargo reads .cargo/config.toml (the macOS link flag) from the folder it is run in, so run it in the example
for (const [name, manifest] of [["fast_hash", "Cargo.toml"], ["hash-tool", "rust/Cargo.toml"]]) {
  const built = run("cargo", ["build", "--release", "--manifest-path", manifest], ex(name));
  check(`cargo builds ${name}`, built.ok, built.out.slice(-600));
}

// ---- neoc runs each example ----
const luaPath = { LUA_PATH: "../text_utils/?.luau;;" }; // the library beside the app, by Lua's own LUA_PATH
let r = run(neoc, ["run", "text_utils.test.lua"], ex("text_utils"));
check("text_utils: its test passes", r.ok && /3 passed/.test(r.out), r.out);
r = run(neoc, ["run", "example.luau"], ex("text_utils"));
check("text_utils: example.luau", r.ok && r.out === "hello-world\tThe quick…\t4", r.out);

r = run(neoc, ["run", "main.luau"], ex("greeter-app"), luaPath);
const greeting = 'hello from The Greeter App, Version Één: the-greeter-app-version-een (5 words, "The Greeter…")';
check("greeter-app: uses text_utils through LUA_PATH", r.ok && r.out === greeting, r.out);
r = run(neoc, ["run", "--allow", "lib:test", "greet.test.lua"], ex("greeter-app"), luaPath);
check("greeter-app: its test passes", r.ok && /1 passed/.test(r.out), r.out);
const greeterBundle = join(work, "greeter.luau");
r = run(neoc, ["bundle", "main.luau", "-o", greeterBundle], ex("greeter-app"), luaPath);
const bundled = r.ok ? run(neoc, ["run", "--allow", "lib:unicode", greeterBundle], work) : r;
check("greeter-app: `neoc bundle` writes one file that runs on its own, without LUA_PATH", bundled.ok && bundled.out === greeting, bundled.out);

r = run(neoc, ["run", "example.luau"], ex("fast_hash"));
check("fast_hash: the native module loads from the package.cpath line and works", r.ok && r.out === "9555e8555c62dcfd\t3\t0.1.0", r.out);
r = run(neoc, ["run", "--no-prompt", "-e", 'require("fast_hash")'], work);
check("fast_hash: refused without being allowed", !r.ok, r.out);

const sample = join(work, "sample.txt");
writeFileSync(sample, "hash me\n");
const digest = createHash("sha256").update("hash me\n").digest("hex");
r = run(neoc, ["run", "main.luau", "--", sample], ex("hash-tool"));
check("hash-tool: `neoc run` hashes a file in Rust", r.ok && r.out === `${digest}  ${sample}`, r.out);
const exe = join(work, "hash-tool-exe");
r = run(neoc, ["compile", ex("hash-tool"), "-o", exe], work);
check("hash-tool: `neoc compile` makes one executable", r.ok, r.out);
const compiled = run(exe, [sample], work, { HOME: work, XDG_CACHE_HOME: join(work, "cache") });
check("hash-tool: the executable runs with no neoc.json, target/ or Luau files beside it", compiled.ok && compiled.out === `${digest}  ${sample}`, compiled.out);

// ---- neocloud-demo on a scratch node ----
const nativeDir = join(work, "native");
mkdirSync(nativeDir);
copyFileSync(join(ex("fast_hash"), "target/release", `libfast_hash.${extension}`), join(nativeDir, `libfast_hash.${extension}`));
const base = "http://127.0.0.1:18540";
let log = "";
const node = spawn(neocloud, ["serve", "--listen", "127.0.0.1:18540", "--node", "ex", "--data-dir", join(work, "data")], {
  stdio: ["ignore", "ignore", "pipe"],
  env: { ...process.env, LUA_CPATH: `${nativeDir}/lib?.${extension};;` }, // how an operator installs native modules
});
node.stderr?.on("data", (chunk) => (log += chunk));
async function until<T>(what: () => Promise<T | undefined>, ms: number): Promise<T | undefined> {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const value = await what().catch(() => undefined);
    if (value !== undefined) return value;
    await sleep(250);
  }
  return undefined;
}

try {
  const up = await until(async () => ((await fetch(`${base}/api/healthz`)).ok ? true : undefined), 120_000);
  if (!up) throw new Error(`the node didn't start:\n${log.slice(-800)}`);
  const platform = (await (await fetch(`${base}/api/platform`)).json()) as { modules?: { native?: string[] } };
  check("the node found fast_hash on its LUA_CPATH", platform.modules?.native?.includes("fast_hash") === true, platform.modules);

  const bundle = join(work, "neocloud-demo.luau");
  r = run(neoc, ["bundle", "main.luau", "-o", bundle], ex("neocloud-demo"), luaPath);
  check("neocloud-demo: `neoc bundle` pulls text_utils in through LUA_PATH", r.ok && /text_utils/.test(readFileSync(bundle, "utf8")), r.out);
  r = run(neocloud, ["deploy", bundle, "--url", base, "--grant-declared"], work);
  check("neocloud-demo: deploys, granting what it declares", r.ok, r.out);

  const title = "Héllo, Wörld! and more";
  const answer = await until(async () => {
    const response = await fetch(`${base}/apps/neocloud-demo/?title=${encodeURIComponent(title)}`);
    return response.ok ? ((await response.json()) as Record<string, unknown>) : undefined;
  }, 15_000);
  check(
    "neocloud-demo: the endpoint uses the Luau library and the native one",
    answer?.slug === "hello-world-and-more" && answer.words === 4 && answer.short === "Héllo, …" && /^[0-9a-f]{16}$/.test(String(answer.hash)) && Number(answer.shard) >= 1 && Number(answer.shard) <= 8,
    answer,
  );
  const hash = String((await (await fetch(`${base}/apps/neocloud-demo/?title=${encodeURIComponent("hello")}`)).json() as { hash: string }).hash);
  check("…and the hash is the one neoc computes for the same text", hash === "9555e8555c62dcfd", hash);
} catch (error) {
  check("the run finished", false, String(error));
} finally {
  node.kill("SIGTERM");
  await sleep(500);
  rmSync(work, { recursive: true, force: true });
}
console.log(failures === 0 ? "\nall example checks pass" : `\n${failures} example check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
