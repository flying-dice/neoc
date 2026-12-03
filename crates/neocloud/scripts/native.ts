/**
 * Multi-file apps, packages and operator-installed native modules end to end, against a node of its own (embedded
 * Postgres in a temporary directory, its `LUA_CPATH` naming a folder that holds the phase-1 fixture library and a broken one):
 *
 * - an app `require`s its own files and a bundled library, deployed as a folder, a .zip, a .tar.gz and a bundle file
 *   (the file `neoc bundle` writes), through the command line and through the control API with the package as the body;
 * - a native library in an app's archive is refused ("installed by the node operator");
 * - an operator's native module is offered (kind `native`), refused to an app until granted, works once granted, and the
 *   cluster view says which node has it; a library that doesn't load is skipped with a log line.
 *
 *   cargo build -p neocloud -p neoc && bun crates/neocloud/scripts/native.ts
 *
 * The fixture is built here, into its own target directory: a native module's mlua is built in module mode, which
 * cannot share a build with the node's.
 */
import { spawn, spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const here = import.meta.dir;
const target = join(here, "../../../target/debug");
const binary = process.env.NEOCLOUD_BIN ?? join(target, "neocloud");
const neoc = process.env.NEOC_BIN ?? join(target, "neoc");
const extension = process.platform === "darwin" ? "dylib" : process.platform === "win32" ? "dll" : "so";
const fixtureTarget = join(here, "../../../target/native-fixture/ok");
// built from its own folder, as a user builds a module: that is where cargo reads the macOS link setting from
const built = spawnSync(process.env.CARGO ?? "cargo", ["build", "--target-dir", fixtureTarget], { stdio: "inherit", cwd: join(here, "../../neoc-module/tests/fixture") });
if (built.status !== 0) throw new Error("building the native fixture failed");
const fixture = join(fixtureTarget, "debug", `${process.platform === "win32" ? "" : "lib"}hello_native.${extension}`);
const work = mkdtempSync(join(tmpdir(), "neocloud-native-"));
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
let failures = 0;
function check(label: string, ok: boolean, detail?: unknown) {
  console.log(`${ok ? "✓" : "✗"} ${label}${detail === undefined ? "" : `  ${typeof detail === "string" ? detail : JSON.stringify(detail)}`}`);
  if (!ok) failures++;
}
const same = (a: unknown, b: string[]) => JSON.stringify([...(Array.isArray(a) ? a : [])].sort()) === JSON.stringify([...b].sort());

// the operator's directory: the fixture (with a summary), and a file that isn't a library
const nativeDir = join(work, "native");
mkdirSync(nativeDir);
copyFileSync(fixture, join(nativeDir, `hello_native.${extension}`));
writeFileSync(join(nativeDir, "hello_native.json"), JSON.stringify({ summary: "Greets people, natively" }));
writeFileSync(join(nativeDir, `broken.${extension}`), "this is not a shared library");

const port = 20000 + Math.floor(Math.random() * 20000);
const base = `http://127.0.0.1:${port}`;
const dataDir = join(work, "node");
let log = "";
// the operator installs native modules where the node's own LUA_CPATH names: `?` stands for the module's name
const node = spawn(binary, ["serve", "--listen", `127.0.0.1:${port}`, "--node", "native-test", "--data-dir", dataDir], {
  stdio: ["ignore", "ignore", "pipe"],
  env: { ...process.env, LUA_CPATH: join(nativeDir, `?.${extension}`) },
});
node.stderr?.on("data", (chunk) => (log += chunk));

async function call(path: string, init: { method?: string; json?: unknown; body?: Uint8Array | string; type?: string } = {}) {
  const headers: Record<string, string> = {};
  if (init.json !== undefined) headers["content-type"] = "application/json";
  if (init.type) headers["content-type"] = init.type;
  const response = await fetch(`${base}${path}`, {
    method: init.method ?? "GET",
    headers,
    body: init.json === undefined ? init.body : JSON.stringify(init.json),
  });
  const text = await response.text();
  let data: any = text;
  try { data = JSON.parse(text); } catch { /* text */ }
  return { status: response.status, data };
}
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
const body = async (app: string, path = "/") => (await call(`/apps/${app}${path}`)).data;
const ran = (app: string, expected: string) => until(async () => ((await body(app)) === expected ? true : undefined), 10_000);
const exec = (cmd: string, args: string[], cwd: string) => {
  const done = spawnSync(cmd, args, { cwd, encoding: "utf8" });
  if (done.status !== 0) throw new Error(`${cmd} ${args.join(" ")}: ${done.stderr || done.stdout}`);
  return done.stdout;
};
const cli = (...args: string[]) => spawnSync(binary, [...args, "--url", base], { encoding: "utf8" });

// ---- the app: its entry, a sibling module, a bundled library, and a public file ----
const app = join(work, "multi");
mkdirSync(join(app, "lib"), { recursive: true });
mkdirSync(join(app, "public"));
writeFileSync(join(app, "neocloud.json"), JSON.stringify({ apis: ["neocloud:http"] }));
writeFileSync(join(app, "main.luau"), `
local http = require("neocloud:http")
local util = require("util")
local again = require("util")
local slug = require("lib.slug")
http.on_request(function() return slug.make(util.name) .. ":" .. tostring(util == again) .. ":" .. util.loads() end)`);
writeFileSync(join(app, "util.luau"), `LOADS = (LOADS or 0) + 1\nreturn { name = "Hello World", loads = function() return tostring(LOADS) end }`);
writeFileSync(join(app, "lib", "slug.luau"), `return { make = function(s) return string.lower((string.gsub(s, " ", "-"))) end }`);
writeFileSync(join(app, "public", "hi.txt"), "hi");
const EXPECTED = "hello-world:true:1";

async function run() {
  // ---- a folder, through the command line ----
  const dir = cli("deploy", app, "--grant-declared");
  check("a folder with its own files and a lib/ folder deploys", dir.status === 0, dir.stderr || dir.stdout);
  check("…and `require` finds the sibling, the lib.slug module, and each module runs once", await ran("multi", EXPECTED), await body("multi"));
  check("…the public file is still served", (await body("multi", "/hi.txt")) === "hi");

  // ---- archives and a bundle, through the command line ----
  exec("zip", ["-qr", join(work, "zipped.zip"), "."], app);
  exec("tar", ["czf", join(work, "tarred.tar.gz"), "-C", app, "."], app);
  exec("tar", ["czf", join(work, "nested.tgz"), "-C", work, "multi"], work);
  for (const [name, file] of [["zipped", "zipped.zip"], ["tarred", "tarred.tar.gz"], ["nested", "nested.tgz"]] as const) {
    const deployed = cli("deploy", join(work, file), "--grant-declared");
    check(`${file} deploys from the command line, named for the file`, deployed.status === 0 && (await ran(name, EXPECTED)), deployed.stderr || deployed.stdout);
  }
  // the bundle: what `neoc bundle` writes from the same files (modules the entry requires travel inside it)
  const bundled = spawnSync(neoc, ["bundle", "main.luau", "-o", join(work, "bundle.luau")], { cwd: app, encoding: "utf8" });
  check("neoc bundle writes the app as one file", bundled.status === 0, bundled.stderr);
  writeFileSync(join(work, "bundled.luau"), readFileSync(join(work, "bundle.luau")));
  const bundleDeploy = cli("deploy", join(work, "bundled.luau"), "--grant-declared");
  check("a bundle file deploys, named for the file, with only what it carries", bundleDeploy.status === 0 && (await ran("bundled", EXPECTED)), (await body("bundled")) + (bundleDeploy.stderr || bundleDeploy.stdout));

  // ---- the control API with the package as the body ----
  const zipBody = readFileSync(join(work, "zipped.zip"));
  const viaZip = await call("/api/apps/apizip/deployments?grant_declared=true&label=zip", { method: "POST", body: zipBody, type: "application/zip" });
  check("the API takes a .zip as the body", viaZip.status === 201 && (await ran("apizip", EXPECTED)), viaZip.data);
  const viaTar = await call("/api/apps/apitar/deployments?grant_declared=true", { method: "POST", body: readFileSync(join(work, "tarred.tar.gz")), type: "application/gzip" });
  check("…a .tar.gz", viaTar.status === 201 && (await ran("apitar", EXPECTED)), viaTar.data);
  const viaBundle = await call("/api/apps/apibundle/deployments?grant_declared=true", { method: "POST", body: readFileSync(join(work, "bundle.luau")), type: "text/plain" });
  check("…and a bundle file", viaBundle.status === 201 && (await ran("apibundle", EXPECTED)), (await body("apibundle")));
  const garbage = await call("/api/apps/garbage/deployments", { method: "POST", body: new Uint8Array([0xff, 0xfe, 0, 1]), type: "application/octet-stream" });
  check("a body that is no package is refused", garbage.status === 400, garbage.data);

  // ---- a native library an app carries is refused ----
  const smuggled = join(work, "smuggled");
  mkdirSync(join(smuggled, "native"), { recursive: true });
  writeFileSync(join(smuggled, "main.luau"), "return nil");
  copyFileSync(fixture, join(smuggled, "native", `hello_native.${extension}`));
  exec("zip", ["-qr", join(work, "smuggled.zip"), "."], smuggled);
  const refused = await call("/api/apps/smuggled/deployments", { method: "POST", body: readFileSync(join(work, "smuggled.zip")), type: "application/zip" });
  check("a native library in an app's archive is refused, saying the operator installs them", refused.status === 400 && /installed by the node operator/.test(refused.data.error), refused.data);
  const refusedDir = cli("deploy", smuggled);
  check("…and in a folder, from the command line", refusedDir.status !== 0 && /installed by the node operator/.test(refusedDir.stderr), refusedDir.stderr);

  // ---- the operator's native module ----
  const platform = (await call("/api/platform")).data;
  check("the platform lists the installed native module, and not the broken one", same(platform.modules?.native, ["hello_native"]), platform.modules?.native);
  check("a library that doesn't load is skipped with a log line", /native module skipped/.test(log) && /broken/.test(log));
  const cluster = (await call("/api/cluster")).data;
  const heard = await until(async () => {
    const nodes = (await call("/api/cluster")).data.nodes as { name: string; native: string[] }[];
    return same(nodes.find((n) => n.name === "native-test")?.native, ["hello_native"]) ? nodes : undefined;
  }, 20_000);
  check("the cluster view says which node has which native module", heard !== undefined, cluster.nodes);

  const natty = `
local http = require("neocloud:http")
local hello = require("hello_native")
http.on_request(function() return hello.greet("world") .. " " .. tostring(hello.add(40, 2)) end)`;
  const deployed = await call("/api/apps/natty/deployments", { method: "POST", json: { files: { "main.luau": natty }, apis: ["neocloud:http", "hello_native"], grant: ["neocloud:http"] } });
  check("an app declaring a native module deploys, with it pending", deployed.status === 201 && same(deployed.data.pending, ["hello_native"]), deployed.data);
  const grants = (await call("/api/apps/natty/grants")).data;
  const offered = (grants.offered as { module: string; kind: string; summary: string }[]).find((o) => o.module === "hello_native");
  check("the grants view offers it as kind native with the operator's summary", offered?.kind === "native" && offered.summary === "Greets people, natively", offered);
  await sleep(1000);
  check("until it is granted the app cannot run", (await call("/apps/natty/")).status !== 200);
  const unknown = await call("/api/apps/natty/grants", { method: "POST", json: { modules: ["not_installed"] } });
  check("granting a native module this node doesn't have is refused", unknown.status === 400 && /isn't installed/.test(unknown.data.error), unknown.data);
  const granted = await call("/api/apps/natty/grants/hello_native?by=cli", { method: "POST" });
  check("the operator's module is grantable like any other", granted.status === 200 && same(granted.data.granted, ["neocloud:http", "hello_native"]), granted.data);
  check("once granted the app calls into it", await ran("natty", "hello, world 42"), await body("natty"));
  await call("/api/apps/natty/grants/hello_native", { method: "DELETE" });
  const stopped = await until(async () => ((await call("/apps/natty/")).status !== 200 ? true : undefined), 10_000);
  check("revoking takes it back", stopped === true);

  // ungranted, an app that probes for it says why, and another app that was never granted it can't see it either
  const prober = await call("/api/apps/prober/deployments", {
    method: "POST",
    json: { files: { "main.luau": `local http = require("neocloud:http")\nlocal ok, err = pcall(require, "hello_native")\nhttp.on_request(function() return tostring(ok) .. ": " .. tostring(err) end)` }, apis: ["neocloud:http"], grant_declared: true },
  });
  const probed = await until(async () => { const text = await body("prober"); return typeof text === "string" && text.startsWith("false") ? text : undefined; }, 10_000);
  check("an app that was never granted it is told so", prober.status === 201 && /isn't granted to prober/.test(probed ?? ""), probed);

  // an app may assign package.cpath, and gains nothing by it: the node's libraries load only when granted, by whatever path
  const direct = JSON.stringify(join(nativeDir, `?.${extension}`));
  const path = JSON.stringify(join(nativeDir, `hello_native.${extension}`));
  const reassigns = await call("/api/apps/reassigns/deployments", {
    method: "POST",
    json: {
      files: {
        "main.luau": `local http = require("neocloud:http")
package.cpath = ${direct}
local by_cpath, why_cpath = pcall(require, "hello_native")
local loaded, why_loadlib = package.loadlib(${path}, "luaopen_hello_native")
http.on_request(function() return tostring(by_cpath) .. ": " .. tostring(why_cpath) .. " | " .. tostring(loaded) .. ": " .. tostring(why_loadlib) end)`,
      },
      apis: ["neocloud:http"],
      grant_declared: true,
    },
  });
  const reassigned = await until(async () => { const text = await body("reassigns"); return typeof text === "string" && text.startsWith("false") ? text : undefined; }, 10_000);
  check(
    "an app that reassigns package.cpath, or calls package.loadlib, still can't load a module it wasn't granted",
    reassigns.status === 201 && (reassigned?.match(/isn't granted to reassigns/g) ?? []).length === 2,
    reassigned,
  );
}

try {
  if (!(await healthy())) throw new Error(`the node didn't start:\n${log}`);
  await run();
} catch (error) {
  check("the run finished", false, String(error));
} finally {
  node.kill("SIGTERM");
  await sleep(500);
  rmSync(work, { recursive: true, force: true });
}
console.log(failures === 0 ? "\nall native and package checks pass" : `\n${failures} native/package check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
