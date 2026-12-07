"""Tests of scripts/lute_gate.py on a stand-in for Lute: no Lute, no neoc, no Rust build.

A stand-in `lute` is a shell script that prints a fixed body, where the word NONCE stands for the `--nonce` argument the
gate hands it, and exits with a fixed status. The cases are the ones that matter: a complete run passes; a run cut short
before its record (status 0, which is what Lute's early exit looks like) fails; so do a forged or stale record, a record
that is not the last line, and a scoreboard below its floor.
"""

import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
GATE = HERE / "lute_gate.py"

PASSING = "PASS  std/a.test.luau\nPASS  std/b.test.luau\n\nPassing: 2 / 2\n"


class GateTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def lute(self, body: str, status: int = 0, name: str = "lute") -> str:
        """A stand-in Lute that prints `body` (NONCE becomes the nonce it was given) and exits with `status`."""
        path = Path(self.dir.name) / name
        path.write_text(
            "#!/bin/sh\n"
            'for word in "$@"; do if [ "$prev" = "--nonce" ]; then nonce="$word"; fi; prev="$word"; done\n'
            f"cat <<'EOF' | sed \"s/NONCE/$nonce/\"\n{body}EOF\n"
            f"exit {status}\n"
        )
        path.chmod(path.stat().st_mode | stat.S_IXUSR)
        return str(path)

    def gate(self, lute: str, *options: str, script_args=()):
        done = subprocess.run(
            [sys.executable, str(GATE), "--lute", lute, *options, "--", "scripts/gate.luau", *script_args],
            capture_output=True,
            text=True,
            check=False,
            env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"},
        )
        return done

    def test_a_complete_run_passes_and_the_record_is_not_echoed(self):
        done = self.gate(self.lute(PASSING + "lute-gate: done NONCE\n"), "--at-least", "2")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(done.stdout, PASSING.rstrip("\n") + "\n")
        self.assertNotIn("lute-gate", done.stdout)

    def test_a_run_cut_short_before_its_record_fails_though_it_exits_0(self):
        done = self.gate(self.lute("PASS  std/a.test.luau\n"), "--at-least", "2")
        self.assertEqual(done.returncode, 1)
        self.assertIn("completion record", done.stderr)

    def test_a_run_that_printed_nothing_fails_though_it_exits_0(self):
        done = self.gate(self.lute(""))
        self.assertEqual(done.returncode, 1)
        self.assertIn("completion record", done.stderr)

    def test_a_forged_or_stale_record_fails(self):
        for record in ("lute-gate: done 0123456789abcdef", "lute-gate: done", "lute-gate: done NONCE extra"):
            with self.subTest(record=record):
                done = self.gate(self.lute(PASSING + record + "\n"))
                self.assertEqual(done.returncode, 1)

    def test_a_record_that_is_not_the_last_line_fails(self):
        done = self.gate(self.lute("lute-gate: done NONCE\nPassing: 2 / 2\n"))
        self.assertEqual(done.returncode, 1)

    def test_each_run_gets_a_nonce_of_its_own(self):
        seen = set()
        for _ in range(3):
            path = Path(self.dir.name) / "nonce.txt"
            lute = self.lute(PASSING + "lute-gate: done NONCE\n")
            # the stand-in records what it was given beside printing it back
            wrapped = Path(self.dir.name) / "recording"
            wrapped.write_text(
                f'#!/bin/sh\nfor word in "$@"; do if [ "$prev" = "--nonce" ]; then echo "$word" >> {path}; fi; prev="$word"; done\n'
                f'exec {lute} "$@"\n'
            )
            wrapped.chmod(wrapped.stat().st_mode | stat.S_IXUSR)
            self.assertEqual(self.gate(str(wrapped)).returncode, 0)
            seen = set(path.read_text().split())
        self.assertEqual(len(seen), 3)
        self.assertTrue(all(len(n) == 16 for n in seen))

    def test_below_the_floor_fails_and_at_or_above_it_passes(self):
        run = self.lute("Passing: 24 / 26\nlute-gate: done NONCE\n")
        below = self.gate(run, "--at-least", "25")
        self.assertEqual(below.returncode, 1)
        self.assertIn("fewer than the floor of 25", below.stderr)
        self.assertEqual(self.gate(run, "--at-least", "24").returncode, 0)

    def test_a_floor_needs_a_passing_line(self):
        done = self.gate(self.lute("lute-gate: done NONCE\n"), "--at-least", "1")
        self.assertEqual(done.returncode, 1)
        self.assertIn("Passing", done.stderr)

    def test_the_scripts_own_failure_passes_through_when_it_is_complete(self):
        done = self.gate(self.lute("Passing: 1 / 2\nlute-gate: done NONCE\n", status=1))
        self.assertEqual(done.returncode, 1)
        self.assertIn("Passing: 1 / 2", done.stdout)
        self.assertEqual(done.stderr, "")

    def test_a_truncated_run_that_also_failed_is_reported_as_cut_short(self):
        done = self.gate(self.lute("PASS  std/a.test.luau\n", status=133))
        self.assertEqual(done.returncode, 1)
        self.assertIn("completion record", done.stderr)

    def test_a_refusal_of_the_usage_passes_through_without_a_record(self):
        done = self.gate(self.lute("unknown option --bogus\n", status=2))
        self.assertEqual(done.returncode, 2)
        self.assertIn("unknown option", done.stdout)

    def test_the_script_arguments_follow_the_nonce(self):
        path = Path(self.dir.name) / "argv.txt"
        lute = Path(self.dir.name) / "argv"
        lute.write_text(
            f'#!/bin/sh\necho "$@" > {path}\nfor word in "$@"; do if [ "$prev" = "--nonce" ]; then n="$word"; fi; prev="$word"; done\n'
            'echo "lute-gate: done $n"\n'
        )
        lute.chmod(lute.stat().st_mode | stat.S_IXUSR)
        self.assertEqual(self.gate(str(lute), script_args=("--at-least", "3", "std/")).returncode, 0)
        words = path.read_text().split()
        self.assertEqual(words[:3], ["run", "scripts/gate.luau", "--nonce"])
        self.assertEqual(words[4:], ["--at-least", "3", "std/"])


if __name__ == "__main__":
    unittest.main()
