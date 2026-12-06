#!/usr/bin/env bun
// Scoreboard for story 030: run Lute's own test files on neoc.
//
//   bun scripts/lute-tests.ts [--neoc path] [--root dir] [--json out.json] [--timeout seconds] [--at-least n] [filter...]
//
// Mirrors `lute test` (crates/neoc-vm-lute/lute/lute/cli/commands/test/init.luau) for ONE file per process:
//   cwd = the root (the Lute checkout unless --root says otherwise); load the file; take test._registered();
//   runner.run; reporter.simple; exit 1 if any case failed, else 0.
// Where it differs from `lute test`:
//   - Lute loads the file with @std/luau loadModule (needs @lute/luau, absent on neoc); here it is
//     `require("./tests/...")`, which neoc resolves by Luau's require-by-string.
//   - Lute runs ALL files in one process, so suites share state; here each file gets its own process
//     (isolation and a per-file timeout) so one file cannot hide or hang another.
//   - The report is the plain `@std/test/reporter` (`simple`), not the CLI's coloured one.
//   - Lute's CLI args (--suite, --case, --list) and `snapshots` are not mirrored.
//   - neoc grants modules and Lute does not: the run allows every native module Lute offers (each `@lute/*` its
//     `definitions` folder declares) through `NEOC_ALLOW`, which the `neoc` processes a test starts inherit (decision 030).
// The scope is the files under <root>/tests/{std,lute,batteries}; Lute's tests/cli exercises the `lute` binary itself.
// Exit status: 0 when every selected file passes, 1 when one fails, 2 when the command is used wrongly. With
// `--at-least n` (CI passes the floor in scripts/lute-tests.floor), 0 when at least n pass and 1 when fewer do: a
// regression from the recorded count fails, and more passing is welcome (raise the floor with it).
// Its own acceptance check is scripts/lute-tests.check.ts, over the fixtures in scripts/lute-tests.fixtures.
import { Glob } from "bun";
import { existsSync } from "node:fs";
import { relative, resolve } from "node:path";

const repo = resolve(import.meta.dir, "..");
const lute = resolve(repo, "crates/neoc-vm-lute/lute");

/**
 * Every native module Lute offers, by the name neoc grants it under: one per file of Lute's `definitions` folder
 * (`net/client.luau` is `@lute/net/client`, `net/init.luau` is `@lute/net`), comma-separated as `NEOC_ALLOW` takes them.
 */
const LUTE_MODULES = [...new Glob("**/*.luau").scanSync({ cwd: `${lute}/definitions` })]
  .map((file) => `@lute/${file.replace(/\.luau$/, "").replace(/\/init$/, "")}`)
  .sort()
  .join(",");

/** How long a file gets after SIGTERM before SIGKILL, and after SIGKILL before it is given up on. */
const GRACE_MS = 2000;
/** How long the output pipes may stay open after the process has ended (a grandchild can hold them). */
const PIPE_GRACE_MS = 1000;

function usage(message: string): never {
  console.error(`${message}\nusage: bun scripts/lute-tests.ts [--neoc path] [--root dir] [--json out.json] [--timeout seconds] [--at-least n] [filter...]`);
  process.exit(2);
}

const args = process.argv.slice(2);
let neoc = resolve(repo, "target/debug/neoc");
let root = lute;
let jsonPath: string | undefined;
let timeoutS = 30;
let atLeast: number | undefined;
const filters: string[] = [];
for (let i = 0; i < args.length; i++) {
  const arg = args[i];
  const operand = () => {
    const value = args[++i];
    if (value === undefined || value.startsWith("--")) usage(`${arg} needs a value`);
    return value;
  };
  if (arg === "--neoc") neoc = resolve(operand());
  else if (arg === "--root") root = resolve(operand());
  else if (arg === "--json") jsonPath = operand();
  else if (arg === "--timeout") {
    const value = operand();
    timeoutS = Number(value);
    if (value.trim() === "" || !Number.isFinite(timeoutS) || timeoutS <= 0) usage(`--timeout needs a positive number of seconds, not ${JSON.stringify(value)}`);
  } else if (arg === "--at-least") {
    const value = operand();
    atLeast = Number(value);
    if (!/^\s*\d+\s*$/.test(value)) usage(`--at-least needs a whole number of files, not ${JSON.stringify(value)}`);
  } else if (arg.startsWith("--")) usage(`unknown option ${arg}`);
  else filters.push(arg);
}
if (!existsSync(neoc)) {
  console.error(`neoc not found at ${neoc}; build it with: cargo build -p neoc (or pass --neoc <path>)`);
  process.exit(2);
}
if (!existsSync(`${root}/tests`)) {
  console.error(root === lute
    ? "Lute checkout missing; run: git submodule update --init crates/neoc-vm-lute/lute"
    : `no tests folder in ${root}`);
  process.exit(2);
}

const files: string[] = [];
for (const dir of ["std", "lute", "batteries"])
  for (const f of new Glob(`${dir}/**/*.test.luau`).scanSync({ cwd: `${root}/tests` })) files.push(f);
files.sort();
const selected = files.filter((f) => filters.every((x) => f.includes(x)));
if (selected.length === 0) {
  console.error(filters.length
    ? `no test file under ${root}/tests matches ${filters.map((f) => JSON.stringify(f)).join(" and ")}`
    : `no test files under ${root}/tests/{std,lute,batteries}`);
  process.exit(2);
}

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

/** Why a file failed: the first failing case `reporter.simple` lists, with its diagnostic, else the first error. */
function firstFailure(out: string): string {
  const lines = out.replace(ansi, "").split("\n").map((l) => l.trim());
  const heading = lines.findIndex((l) => /^Failed Tests \(\d+\):$/.test(l));
  const first = heading < 0 ? -1 : lines.findIndex((l, i) => i > heading && l.startsWith("❌"));
  if (first >= 0) {
    const name = lines[first].replace(/^❌\s*/, "");
    const detail: string[] = [];
    for (const l of lines.slice(first + 1)) {
      if (!l || l.startsWith("❌") || l === "Stacktrace:" || /^-+$/.test(l)) break;
      detail.push(l);
    }
    // An assertion or hook prints its place, then what failed; a runtime error prints only its message.
    const [where, what] = detail;
    const diagnostic = what !== undefined && /:\d+$/.test(where) ? `${what} (${where})` : (where ?? "");
    return clip(diagnostic ? `${name}: ${diagnostic}` : name);
  }
  const counted = lines.find((l) => /^Failed: [1-9]\d*/.test(l));
  if (counted && heading < 0) return `${counted.replace(/^Failed: (\d+).*/, "$1")} case(s) failed and the reporter listed none (the runner could not record them)`;
  const text = lines.filter((l) => l && !/^[=-]+$/.test(l));
  const hit = text.find((l) => /error|Error|failed|FAIL|❌/.test(l) && !l.startsWith("stack traceback"));
  return clip(hit ?? text[0] ?? "no output");
}

function clip(line: string): string {
  return line.length > 200 ? `${line.slice(0, 199)}…` : line;
}

/** Whether `promise` settles within `ms`. */
function within(promise: Promise<unknown>, ms: number): Promise<boolean> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<boolean>((done) => { timer = setTimeout(() => done(false), ms); });
  return Promise.race([promise.then(() => true, () => true), late]).finally(() => clearTimeout(timer));
}

/** Reads `stream` into `chunks` until it ends or is cancelled. */
async function pump(reader: ReadableStreamDefaultReader<Uint8Array>, chunks: Uint8Array[]): Promise<void> {
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) return;
      chunks.push(value);
    }
  } catch {
    // Cancelled after the deadline: keep what was read.
  }
}

/**
 * Runs one file. A file that outlives the timeout gets SIGTERM (neoc's graceful shutdown), then SIGKILL after a grace,
 * and the output pipes are read only briefly past the process's end, so nothing can hold the run past
 * timeout + 2 × GRACE_MS + PIPE_GRACE_MS.
 */
async function run(file: string): Promise<Result> {
  // Lute has no permission model, so every `@lute/*` module is there for a script as it is under `lute test`; neoc
  // asks its policy about each one by its `@lute/<module>` name, and `NEOC_ALLOW` grants them all, to this run and to
  // every `neoc` a test starts (Lute's own tests run `process.execPath()` on files they write). No built-in `std:*` or
  // `lib:*` module is named, but this is effectively full trust: `@lute/process` runs any program and reads and writes
  // the environment, as `std:process` does (decision 031). `--no-prompt` keeps a run from waiting on a terminal.
  const proc = Bun.spawn([neoc, "run", "--no-prompt", "-e", driver(file)], {
    cwd: root, stdout: "pipe", stderr: "pipe", stdin: "ignore",
    env: { ...process.env, NEOC_ALLOW: LUTE_MODULES },
  });
  const out: Uint8Array[] = [];
  const err: Uint8Array[] = [];
  const readers = [proc.stdout.getReader(), proc.stderr.getReader()];
  const drained = Promise.all([pump(readers[0], out), pump(readers[1], err)]);

  let timedOut = false;
  if (!(await within(proc.exited, timeoutS * 1000))) {
    timedOut = true;
    proc.kill("SIGTERM");
    if (!(await within(proc.exited, GRACE_MS))) {
      proc.kill("SIGKILL");
      await within(proc.exited, GRACE_MS);
    }
  }
  if (!(await within(drained, PIPE_GRACE_MS))) for (const reader of readers) reader.cancel().catch(() => {});

  const code = proc.exitCode;
  const text = new TextDecoder().decode(Buffer.concat(out)) + "\n" + new TextDecoder().decode(Buffer.concat(err));
  const pass = !timedOut && code === 0;
  const reason = pass ? "" : timedOut ? `timed out after ${timeoutS}s` : firstFailure(text);
  return { file, pass, reason, exit: timedOut ? null : code, timedOut };
}

for (const file of selected) {
  const result = await run(file);
  results.push(result);
  console.log(`${result.pass ? "PASS" : "FAIL"}  ${file}${result.reason ? `  ${result.reason}` : ""}`);
}

const n = results.filter((r) => r.pass).length;
console.log(`\nPassing: ${n} / ${selected.length}`);
if (jsonPath) {
  const report = { neoc: relative(repo, neoc), root: relative(repo, root), passing: n, total: selected.length, results };
  await Bun.write(jsonPath, JSON.stringify(report, null, 2) + "\n");
}
if (atLeast !== undefined) {
  if (n < atLeast) console.log(`Regression: ${n} pass, fewer than the floor of ${atLeast}`);
  else if (n > atLeast) console.log(`Above the floor of ${atLeast}: raise scripts/lute-tests.floor to ${n}`);
  process.exit(n >= atLeast ? 0 : 1);
}
process.exit(n === selected.length ? 0 : 1);
