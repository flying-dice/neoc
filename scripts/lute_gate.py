#!/usr/bin/env python3
"""Runs a Luau gate script on the pinned Lute and trusts its output, never its exit status alone.

    scripts/lute_gate.py [--at-least N] [--lute PATH] -- scripts/lute-tests.luau [script args...]

Lute v1.0.0 can end a run early with status 0 when the script is waiting on a process, a file or a child VM (the
main loop reads "any work?" in several steps while another thread queues it:
.issues/lute/a-child-vm-call-can-end-the-run-early.md). A gate that runs *on* Lute and waits on neoc is exactly such a
script, so a cut-short run could exit 0 and read as a pass. This wrapper hands the script a nonce of its own choosing
(`--nonce <token>` after the script's path), and the script prints `lute-gate: done <nonce>` as its last line once it has
reached its verdict. The run passes only when

  - that record, with this run's nonce, is the last line (a stale or forged line has another nonce),
  - with `--at-least N`, a `Passing: P / T` line has P >= N,

whatever the exit status says; the wrapper then exits with the script's own status (so a script that says it failed
still fails), and with 1 when the record or the count is missing. A refusal of the usage itself (status 2, before
anything runs) is passed through. The
record is not echoed: what the wrapper prints is what the script printed, so a comparison of two runs is not thrown off
by a nonce. Stdlib only.
"""

from __future__ import annotations

import re
import secrets
import subprocess
import sys
from pathlib import Path

RECORD = "lute-gate: done"
PASSING = re.compile(r"^Passing: (\d+) / (\d+)$")
USAGE_REFUSED = 2

HERE = Path(__file__).resolve().parent


def verdict(stdout: str, status: int, nonce: str, at_least: int | None) -> tuple[str, str | None]:
    """The output to show and why the run fails (None when it passes)."""
    lines = stdout.split("\n")
    while lines and lines[-1] == "":
        lines.pop()
    if status == USAGE_REFUSED:
        return "\n".join(lines) + ("\n" if lines else ""), None
    record = f"{RECORD} {nonce}"
    if not lines or lines[-1] != record:
        shown = "\n".join(lines) + ("\n" if lines else "")
        return shown, (
            f"the run did not end with its completion record `{record}` (exit status {status}): "
            "it was cut short or it is not the run that was asked for"
        )
    shown_lines = lines[:-1]
    shown = "\n".join(shown_lines) + ("\n" if shown_lines else "")
    if at_least is not None:
        counts = [int(m.group(1)) for line in shown_lines if (m := PASSING.match(line))]
        if not counts:
            return shown, "no `Passing: N / M` line in the run's output"
        if counts[-1] < at_least:
            return shown, f"{counts[-1]} pass, fewer than the floor of {at_least}"
    return shown, None


def lute_path(given: str | None) -> str:
    if given:
        return given
    out = subprocess.run(["sh", str(HERE / "lute.sh"), "--path"], capture_output=True, text=True, check=False)
    if out.returncode != 0:
        sys.stderr.write(out.stderr)
        sys.exit(out.returncode)
    return out.stdout.strip()


def main(argv: list[str]) -> int:
    at_least: int | None = None
    lute: str | None = None
    rest = list(argv)
    while rest and rest[0] != "--":
        flag = rest.pop(0)
        if flag == "--at-least" and rest:
            value = rest.pop(0)
            if not value.isdigit():
                sys.stderr.write(f"lute_gate: --at-least needs a whole number, not {value!r}\n")
                return 2
            at_least = int(value)
        elif flag == "--lute" and rest:
            lute = rest.pop(0)
        else:
            sys.stderr.write(f"lute_gate: unknown or incomplete option {flag}\n")
            return 2
    if len(rest) < 2:
        sys.stderr.write("usage: lute_gate.py [--at-least N] [--lute PATH] -- <script.luau> [args...]\n")
        return 2
    script, script_args = rest[1], rest[2:]
    nonce = secrets.token_hex(8)
    ran = subprocess.run(
        [lute_path(lute), "run", script, "--nonce", nonce, *script_args],
        stdout=subprocess.PIPE,
        stderr=None,
        text=True,
        errors="replace",
        check=False,
    )
    shown, why = verdict(ran.stdout, ran.returncode, nonce, at_least)
    sys.stdout.write(shown)
    sys.stdout.flush()
    if why is not None:
        sys.stderr.write(f"lute_gate: FAILED: {why}\n")
        return 1
    return ran.returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
