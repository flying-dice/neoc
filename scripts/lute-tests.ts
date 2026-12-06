#!/usr/bin/env bun
// Scoreboard for step 1 of story 030: run Lute's own test files on neoc.
//
//   bun scripts/lute-tests.ts [--neoc path] [--json out.json] [--timeout seconds] [filter...]
//
// Mirrors `lute test` (crates/neoc-vm-lute/lute/lute/cli/commands/test/init.luau) for ONE file per process:
//   cwd = the Lute checkout; load the file; take test._registered(); runner.run; reporter.simple;
//   exit 1 if any case failed, else 0.
// Where it differs from `lute test`:
//   - Lute loads the file with @std/luau loadModule (needs @lute/luau, absent on neoc); here it is
//     `require("./tests/...")`, which neoc resolves by Luau's require-by-string.
//   - Lute runs ALL files in one process, so suites share state; here each file gets its own process
//     (isolation and a per-file timeout) so one file cannot hide or hang another.
//   - The report is the plain `@std/test/reporter` (`simple`), not the CLI's coloured one.
//   - Lute's CLI args (--suite, --case, --list) and `snapshots` are not mirrored.
//   - neoc grants modules and Lute does not: the run allows every module (`-A`), as Lute offers them all.
// The scope is the 26 files under tests/{std,lute,batteries}; tests/cli exercises the `lute` binary itself.
import { Glob } from "bun";
import { existsSync } from "node:fs";
import { relative, resolve } from "node:path";

const root = resolve(import.meta.dir, "..");
const lute = resolve(root, "crates/neoc-vm-lute/lute");

const args = process.argv.slice(2);
let neoc = resolve(root, "target/debug/neoc");
let jsonPath: string | undefined;
let timeoutS = 30;
const filters: string[] = [];
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--neoc") neoc = resolve(args[++i]);
  else if (args[i] === "--json") jsonPath = args[++i];
  else if (args[i] === "--timeout") timeoutS = Number(args[++i]);
  else filters.push(args[i]);
}
if (!existsSync(neoc)) {
  console.error(`neoc not found at ${neoc}; build it with: cargo build -p neoc (or pass --neoc <path>)`);
  process.exit(2);
}
if (!existsSync(`${lute}/tests`)) {
  console.error("Lute checkout missing; run: git submodule update --init crates/neoc-vm-lute/lute");
  process.exit(2);
}

const files: string[] = [];
for (const dir of ["std", "lute", "batteries"])
  for (const f of new Glob(`${dir}/**/*.test.luau`).scanSync({ cwd: `${lute}/tests` })) files.push(f);
files.sort();
const selected = files.filter((f) => filters.every((x) => f.includes(x)));

const driver = (file: string) => `
local ps = require("@std/process")
local test = require("@std/test")
local runner = require("@std/test/runner")
local reporter = require("@std/test/reporter")
local ok, err = pcall(require, "./tests/${file.replace(/\.luau$/, "")}")
if not ok then
	print("Error loading tests/${file}: " .. tostring(err))
	ps.exit(1)
end
local result = runner.run(test._registered())
reporter.simple(result)
ps.exit(if result.failed ~= 0 then 1 else 0)
`;

type Result = { file: string; pass: boolean; reason: string; exit: number | null; timedOut: boolean };
const results: Result[] = [];
const ansi = /\x1b\[[0-9;]*m/g;

function firstError(out: string): string {
  const lines = out.replace(ansi, "").split("\n").map((l) => l.trim()).filter(Boolean);
  const hit = lines.find((l) => /error|Error|failed|FAIL|❌/.test(l) && !l.startsWith("stack traceback"));
  return (hit ?? lines[0] ?? "no output").slice(0, 200);
}

for (const file of selected) {
  // `-A`: Lute has no permission model, so every `@lute/*` module is there for a script as it is under `lute test`;
  // neoc asks its policy about each one by its `@lute/<module>` name, and granting them all mirrors Lute. `--no-prompt`
  // keeps a run from waiting on a terminal.
  const proc = Bun.spawn([neoc, "run", "-A", "--no-prompt", "-e", driver(file)], {
    cwd: lute, stdout: "pipe", stderr: "pipe",
  });
  let timedOut = false;
  const timer = setTimeout(() => { timedOut = true; proc.kill(); }, timeoutS * 1000);
  const [out, err] = await Promise.all([new Response(proc.stdout).text(), new Response(proc.stderr).text()]);
  const code = await proc.exited;
  clearTimeout(timer);
  const pass = !timedOut && code === 0;
  const reason = pass ? "" : timedOut ? `timed out after ${timeoutS}s` : firstError(out + "\n" + err);
  results.push({ file, pass, reason, exit: timedOut ? null : code, timedOut });
  console.log(`${pass ? "PASS" : "FAIL"}  ${file}${reason ? `  ${reason}` : ""}`);
}

const n = results.filter((r) => r.pass).length;
console.log(`\nPassing: ${n} / ${selected.length}`);
if (jsonPath) await Bun.write(jsonPath, JSON.stringify({ neoc: relative(root, neoc), passing: n, total: selected.length, results }, null, 2) + "\n");
process.exit(n === selected.length ? 0 : 1);
