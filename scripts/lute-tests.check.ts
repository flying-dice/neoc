#!/usr/bin/env bun
// Acceptance check for the scoreboard (scripts/lute-tests.ts) itself, over scripts/lute-tests.fixtures:
// it tells a passing file from a failing one, names the first failing case, ends hung runs, and refuses bad usage.
//
//   cargo build -p neoc && bun scripts/lute-tests.check.ts
import { resolve } from "node:path";

const repo = resolve(import.meta.dir, "..");
const fixtures = resolve(import.meta.dir, "lute-tests.fixtures");

type Run = { code: number; out: string; err: string; seconds: number };
async function scoreboard(...args: string[]): Promise<Run> {
  const started = performance.now();
  const proc = Bun.spawn(["bun", resolve(import.meta.dir, "lute-tests.ts"), ...args], { cwd: repo, stdout: "pipe", stderr: "pipe" });
  const [out, err, code] = await Promise.all([new Response(proc.stdout).text(), new Response(proc.stderr).text(), proc.exited]);
  return { code, out, err, seconds: (performance.now() - started) / 1000 };
}

let failures = 0;
function check(name: string, ok: boolean, run?: Run) {
  console.log(`${ok ? "ok  " : "FAIL"}  ${name}`);
  if (!ok) {
    failures++;
    if (run) console.log(`      exit ${run.code}\n${(run.out + run.err).replace(/^/gm, "      | ")}`);
  }
}

const both = await scoreboard("--root", fixtures, "std/");
check("a passing file is PASS", both.out.includes("PASS  std/pass.test.luau\n"), both);
check("a failing file is FAIL with its first failing case and diagnostic",
  both.out.includes("FAIL  std/fail.test.luau  fixture.fails on purpose: eq: 1 ~= 2 (tests/std/fail.test.luau:11)\n"), both);
check("the count is given and a failure exits 1", both.out.includes("Passing: 1 / 2") && both.code === 1, both);

const pass = await scoreboard("--root", fixtures, "std/pass");
check("all passing exits 0", pass.code === 0 && pass.out.includes("Passing: 1 / 1"), pass);

const floorMet = await scoreboard("--root", fixtures, "--at-least", "1", "std/");
check("--at-least passes when the floor is met though a file fails", floorMet.code === 0 && floorMet.out.includes("Passing: 1 / 2"), floorMet);
const floorMissed = await scoreboard("--root", fixtures, "--at-least", "2", "std/");
check("--at-least fails when fewer pass, and says so", floorMissed.code === 1 && floorMissed.out.includes("fewer than the floor of 2"), floorMissed);
const floorBelow = await scoreboard("--root", fixtures, "--at-least", "0", "std/");
check("--at-least names a floor to raise", floorBelow.code === 0 && floorBelow.out.includes("raise scripts/lute-tests.floor to 1"), floorBelow);

const none = await scoreboard("--root", fixtures, "no-such-file");
check("a selection matching no file exits 2 and says so", none.code === 2 && none.err.includes("matches"), none);

const hang = await scoreboard("--root", fixtures, "--timeout", "1", "hang");
check("a file that never ends is FAIL at its timeout", hang.code === 1 && hang.out.includes("timed out after 1s"), hang);

const stubborn = await scoreboard("--root", fixtures, "--neoc", resolve(fixtures, "stubborn-neoc.sh"), "--timeout", "1", "hang");
check(`a run that ignores SIGTERM and leaves its pipes held still ends (${stubborn.seconds.toFixed(1)}s)`,
  stubborn.code === 1 && stubborn.out.includes("timed out after 1s") && stubborn.seconds < 10, stubborn);

for (const [args, why] of [
  [["--timeout"], "--timeout needs a value"],
  [["--json"], "--json needs a value"],
  [["--neoc"], "--neoc needs a value"],
  [["--timeout", "--json", "x.json"], "--timeout needs a value"],
  [["--timeout", "0"], "positive number"],
  [["--timeout", "-1"], "positive number"],
  [["--timeout", "Infinity"], "positive number"],
  [["--timeout", "soon"], "positive number"],
  [["--at-least"], "--at-least needs a value"],
  [["--at-least", "two"], "whole number"],
  [["--at-least", "1.5"], "whole number"],
  [["--at-least", "-1"], "whole number"],
  [["--bogus"], "unknown option"],
] as const) {
  const run = await scoreboard("--root", fixtures, ...args);
  check(`${args.join(" ")} is refused before any file runs`, run.code === 2 && run.err.includes(why) && !run.out.includes("PASS") && !run.out.includes("FAIL"), run);
}

console.log(failures ? `\n${failures} check(s) failed` : "\nall checks pass");
process.exit(failures ? 1 : 0);
