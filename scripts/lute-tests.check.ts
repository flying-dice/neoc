#!/usr/bin/env bun
// Acceptance check for the scoreboard (scripts/lute-tests.ts) itself, over scripts/lute-tests.fixtures:
// it tells a passing file from a failing one, names the first failing case, accepts a file that fails only its expected
// gap (and nothing else), ends hung runs, and refuses bad usage.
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
check("--at-least fails when a file fails though the floor is met, naming it",
  floorMet.code === 1 && floorMet.out.includes("Passing: 1 / 2") && floorMet.out.includes("Regression: 1 file fails: std/fail.test.luau"), floorMet);
const floorMissed = await scoreboard("--root", fixtures, "--at-least", "2", "std/");
check("--at-least fails when fewer pass, and says so", floorMissed.code === 1 && floorMissed.out.includes("fewer than the floor of 2"), floorMissed);
const floorBelow = await scoreboard("--root", fixtures, "--at-least", "0", "std/pass");
check("--at-least names a floor to raise", floorBelow.code === 0 && floorBelow.out.includes("raise scripts/lute-tests.floor to 1"), floorBelow);
const floorGap = await scoreboard("--root", fixtures, "--at-least", "0", "batteries/gap.test");
check("--at-least passes a file that fails only its expected gap", floorGap.code === 0 && floorGap.out.includes("GAP   batteries/gap.test.luau"), floorGap);
const floorGapToFail = await scoreboard("--root", fixtures, "--at-least", "0", "batteries/gapmore");
check("--at-least fails when a file with an expected gap fails outside it (GAP turned FAIL)",
  floorGapToFail.code === 1 && floorGapToFail.out.includes("Regression: 1 file fails: batteries/gapmore.test.luau"), floorGapToFail);

// expected gaps (the root's gaps.json): a file that fails only listed cases meets the goal, any other failure does not
const gap = await scoreboard("--root", fixtures, "batteries/gap.test");
check("a file failing only its expected gap is GAP and exits 0",
  gap.code === 0 && gap.out.includes("GAP   batteries/gap.test.luau  fails only its expected gap (fixture gap): gap.is not built\n")
    && gap.out.includes("Passing: 0 / 1") && gap.out.includes("Expected gaps: 1 (batteries/gap.test.luau)"), gap);
const gapMore = await scoreboard("--root", fixtures, "batteries/gapmore");
check("a file failing a case outside its gap is FAIL, naming that case, and exits 1",
  gapMore.code === 1 && gapMore.out.includes("FAIL  batteries/gapmore.test.luau  fails outside its expected gap: gapmore.regressed\n"), gapMore);
const gapStale = await scoreboard("--root", fixtures, "batteries/gapstale");
check("a listed case that passes is reported as a stale gap",
  gapStale.code === 0 && gapStale.out.includes("GAP   batteries/gapstale.test.luau")
    && gapStale.out.includes("stale gap: remove from scripts/lute-tests.fixtures/gaps.json, these now pass: gapstale.was built since"), gapStale);
const unreported = await scoreboard("--root", fixtures, "--neoc", resolve(fixtures, "unreported-neoc.sh"), "batteries/gap.test");
check("a file whose reporter counts more failures than it names is FAIL, not GAP, and exits 1",
  unreported.code === 1 && unreported.out.includes("FAIL  batteries/gap.test.luau  the reporter counts 2 failed but names 1")
    && !unreported.out.includes("GAP "), unreported);
const noGap = await scoreboard("--root", fixtures, "std/fail");
check("a failing file with no gap listed stays FAIL", noGap.code === 1 && noGap.out.includes("FAIL  std/fail.test.luau") && !noGap.out.includes("GAP"), noGap);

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
