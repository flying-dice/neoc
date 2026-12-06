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
// Expected gaps: a file may fail only the cases a decision leaves unbuilt (decision 032: `std/luau`'s
// `LuauTypeofModuleSuite` typeofModule cases). They are listed by file and full case name in
// scripts/lute-tests.gaps.json (for another --root, its own gaps.json, if any). A file whose failed cases are all
// listed for it is GAP, not FAIL; one that fails any other case, or fails without the reporter naming every failure
// its `Failed: n` total counts, is FAIL; a listed case that passes is reported as a stale gap to remove from the list.
// Exit status: 0 when every selected file passes or is GAP, 1 when one fails, 2 when the command is used wrongly. With
// `--at-least n` (CI passes the floor in scripts/lute-tests.floor), 0 when at least n pass and none fails, 1 when fewer
// pass or any file fails (a GAP that turns FAIL included): a regression from the recorded count fails, and more
// passing is welcome (raise the floor with it).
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

/**
 * The expected gaps of the tests folder: for each file (as listed, `std/luau.test.luau`), the full names of the cases it
 * is expected to fail and why. Lute's are in scripts/lute-tests.gaps.json; another root keeps its own in `gaps.json`.
 */
type Gaps = Record<string, { why: string; cases: string[] }>;
const gapsPath = root === lute ? resolve(import.meta.dir, "lute-tests.gaps.json") : resolve(root, "gaps.json");
const gaps: Gaps = existsSync(gapsPath) ? await Bun.file(gapsPath).json() : {};

/** The driver (scripts/lute-tests.driver.luau, shared with the specification) for one file, with its path filled in. */
const driverTemplate = await Bun.file(resolve(import.meta.dir, "lute-tests.driver.luau")).text();
const driver = (file: string) => driverTemplate.replaceAll("@FILE@", file.replace(/\.luau$/, ""));

type Result = {
  file: string;
  pass: boolean;
  /** Fails only cases its expected gap lists. */
  gap: boolean;
  reason: string;
  exit: number | null;
  timedOut: boolean;
  /** The cases the reporter listed as failed, in its order. */
  failedCases: string[];
};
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

/**
 * What `reporter.simple` reported: the full names it lists under `Failed Tests (n):`, the `n` it gives there, and the
 * total of its `Failed: n` line (the last one, after the list), each `undefined` when it is not there.
 */
function reported(out: string): { names?: string[]; listed?: number; total?: number } {
  const lines = out.replace(ansi, "").split("\n").map((l) => l.trim());
  const heading = lines.findIndex((l) => /^Failed Tests \(\d+\):$/.test(l));
  const after = lines.slice(heading + 1);
  const totalLine = after.findLast((l) => /^Failed: \d+/.test(l));
  const total = totalLine === undefined ? undefined : Number(totalLine.replace(/^Failed: (\d+).*/, "$1"));
  if (heading < 0) return { total };
  const listed = Number(lines[heading].replace(/^Failed Tests \((\d+)\):$/, "$1"));
  const names = after.filter((l) => l.startsWith("❌")).map((l) => l.replace(/^❌\s*/, ""));
  return { names, listed, total };
}

/**
 * The full names of the cases `reporter.simple` lists under `Failed Tests (n):`, or `undefined` when it lists fewer
 * than it counts, no list at all (a file that did not load, a run that was killed), or names fewer failures than its
 * `Failed: n` total counts (a case and its `afterEach` hook failing name one case twice and count it once).
 */
function failedCases(out: string): string[] | undefined {
  const { names, listed, total } = reported(out);
  if (names === undefined || names.length !== listed || total !== new Set(names).size) return undefined;
  return names;
}

/** Why the reporter's failures cannot be trusted to be all of them, when its total and its list disagree. */
function unreported(out: string): string | undefined {
  const { names, total } = reported(out);
  if (names === undefined || total === undefined) return undefined;
  const named = new Set(names).size;
  return named === total ? undefined : `the reporter counts ${total} failed but names ${named}: ${clip(names.join(", "))}`;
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
  const failed = pass || timedOut ? undefined : failedCases(text);
  const expected = gaps[file]?.cases ?? [];
  const unexpected = failed?.filter((name) => !expected.includes(name)) ?? [];
  const gap = !pass && code === 1 && failed !== undefined && failed.length > 0 && unexpected.length === 0;
  let reason = "";
  if (gap) reason = `fails only its expected gap (${gaps[file].why}): ${failed.join(", ")}`;
  else if (timedOut) reason = `timed out after ${timeoutS}s`;
  else if (!pass) reason = expected.length && unexpected.length ? clip(`fails outside its expected gap: ${unexpected.join(", ")}`) : unreported(text) ?? firstFailure(text);
  return { file, pass, gap, reason, exit: timedOut ? null : code, timedOut, failedCases: failed ?? [] };
}

/** The cases listed for `result`'s file that no longer fail: the gap list should lose them. */
function stale(result: Result): string[] {
  if (!result.pass && !result.gap) return [];
  return (gaps[result.file]?.cases ?? []).filter((name) => !result.failedCases.includes(name));
}

for (const file of selected) {
  const result = await run(file);
  results.push(result);
  const label = result.pass ? "PASS" : result.gap ? "GAP " : "FAIL";
  console.log(`${label}  ${file}${result.reason ? `  ${result.reason}` : ""}`);
  const passed = stale(result);
  if (passed.length) console.log(`      stale gap: remove from ${relative(repo, gapsPath)}, these now pass: ${passed.join(", ")}`);
}

const n = results.filter((r) => r.pass).length;
const withGap = results.filter((r) => r.gap).map((r) => r.file);
console.log(`\nPassing: ${n} / ${selected.length}`);
if (withGap.length) console.log(`Expected gaps: ${withGap.length} (${withGap.join(", ")}); every other case passes`);
if (jsonPath) {
  const report = { neoc: relative(repo, neoc), root: relative(repo, root), passing: n, gaps: withGap.length, total: selected.length, results };
  await Bun.write(jsonPath, JSON.stringify(report, null, 2) + "\n");
}
if (atLeast !== undefined) {
  const failing = results.filter((r) => !r.pass && !r.gap).map((r) => r.file);
  if (n < atLeast) console.log(`Regression: ${n} pass, fewer than the floor of ${atLeast}`);
  else if (n > atLeast) console.log(`Above the floor of ${atLeast}: raise scripts/lute-tests.floor to ${n}`);
  if (failing.length) console.log(`Regression: ${failing.length} file${failing.length === 1 ? "" : "s"} fail${failing.length === 1 ? "s" : ""}: ${failing.join(", ")}`);
  process.exit(n >= atLeast && failing.length === 0 ? 0 : 1);
}
process.exit(n + withGap.length === selected.length ? 0 : 1);
