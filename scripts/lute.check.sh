#!/usr/bin/env bash
# The stand-in's body holds `$@` in single quotes on purpose: it is written out as text (SC2016).
# shellcheck disable=SC2016
#
# Checks the completion check of scripts/lute.sh on a stand-in Lute, with no Lute, no neoc and no Rust build (CI's lint
# job runs it): that a complete run passes and a run cut short does not, whatever the exit status.
#
#   scripts/lute.check.sh [launcher]   (default: the lute.sh beside this file)
#
# The launcher is sourced with LUTE_SH_FUNCTIONS_ONLY=1, which makes it define its functions and stop (it runs and
# fetches nothing), and `lute_gated_run` is called with a stand-in `lute`: a shell script that prints a fixed body, where
# the word NONCE stands for the `--nonce` argument it is given, and exits with a fixed status. The cases are the ones
# that matter: a complete run passes; a run cut short before its record (status 0, which is what Lute's early exit looks
# like, or a crash) fails; so do a forged, stale or misplaced record and a scoreboard below its floor.
#
# Exit status: 0 when every case gives what it should; 1 otherwise, after every case has run.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
launcher="${1:-$here/lute.sh}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# shellcheck disable=SC1090
LUTE_SH_FUNCTIONS_ONLY=1 . "$launcher"

failures=0
n=0

# A stand-in Lute that prints $1 (NONCE becomes the nonce it was given) and exits with status $2 (default 0).
standin() {
  n=$((n + 1))
  stand="$tmp/lute-$n"
  {
    echo '#!/bin/sh'
    echo 'for word in "$@"; do if [ "$prev" = "--nonce" ]; then nonce="$word"; fi; prev="$word"; done'
    echo "echo \"\$@\" >> \"$tmp/argv-$n\""
    echo "echo \"\$nonce\" >> \"$tmp/nonces\""
    printf "cat <<'EOF' | sed \"s/NONCE/\$nonce/\"\n%sEOF\n" "$1"
    echo "exit ${2:-0}"
  } >"$stand"
  chmod +x "$stand"
}

# Runs the gated launcher over the stand-in with the given script arguments; sets status, out and err.
gated() {
  status=0
  # in a subshell: the gated run replaces the shell's traps, and this script's own EXIT trap must survive it
  (lute_gated_run "$stand" run scripts/lute-tests.luau "$@") >"$tmp/out" 2>"$tmp/err" || status=$?
  out="$(cat "$tmp/out")"
  err="$(cat "$tmp/err")"
}

# check <name> <status wanted> [stdout wanted] [stderr part wanted]
check() {
  local name="$1" want="$2" wantout="${3-}" werr="${4-}" ok=1
  [ "$status" = "$want" ] || ok=0
  [ -z "$wantout" ] || [ "$out" = "$wantout" ] || ok=0
  [ -z "$werr" ] || [[ "$err" == *"$werr"* ]] || ok=0
  if [ "$ok" = 1 ]; then
    echo "ok    $name"
  else
    echo "FAIL  $name"
    echo "      status $status (wanted $want), stdout: $out, stderr: $err"
    failures=$((failures + 1))
  fi
}

passing=$'PASS  std/a.test.luau\nPASS  std/b.test.luau\n\nPassing: 2 / 2\n'

standin "${passing}lute-gate: done NONCE
"
gated --at-least 2
check "a complete run passes, and the record is not echoed" 0 "${passing%$'\n'}"

standin $'PASS  std/a.test.luau\n'
gated --at-least 2
check "a run cut short before its record fails though it exits 0" 1 "" "completion record"

standin ""
gated
check "a run that printed nothing fails though it exits 0" 1 "" "completion record"

standin $'PASS  std/a.test.luau\n' 133
gated
check "a run that crashed before its record fails" 1 "" "completion record"

for record in "lute-gate: done 0123456789abcdef" "lute-gate: done" "lute-gate: done NONCE extra"; do
  standin "${passing}${record}
"
  gated
  check "a forged or stale record fails ($record)" 1 "" "completion record"
done

standin $'lute-gate: done NONCE\nPassing: 2 / 2\n'
gated
check "a record that is not the last line fails" 1 "" "completion record"

standin $'Passing: 24 / 26\nlute-gate: done NONCE\n'
gated --at-least 25
check "below the floor fails, and the verified record is stripped from what is printed" 1 "Passing: 24 / 26" "fewer than the floor of 25"
gated --at-least 24
check "at the floor passes" 0 "Passing: 24 / 26"

standin $'lute-gate: done NONCE\n'
gated --at-least 1
check "a floor needs a Passing line" 1 "" "Passing"

standin $'Passing: 1 / 2\nlute-gate: done NONCE\n' 1
gated
check "a complete run that failed passes its own status through, quietly" 1 "Passing: 1 / 2"
[ -z "$err" ] || {
  echo "FAIL  a complete failing run says nothing on stderr: $err"
  failures=$((failures + 1))
}

standin $'unknown option --bogus\n' 2
gated
check "a refusal of the usage passes through without a record" 2 "unknown option --bogus"

standin "${passing}lute-gate: done NONCE
"
gated --at-least 3 std/
if [[ "$(cat "$tmp/argv-$n")" =~ ^run\ scripts/lute-tests.luau\ --at-least\ 3\ std/\ --nonce\ [0-9a-f]{16}$ ]]; then
  echo "ok    the script's arguments come first and the nonce last"
else
  echo "FAIL  the script's arguments come first and the nonce last: $(cat "$tmp/argv-$n")"
  failures=$((failures + 1))
fi
# the stand-in is told a floor of 3 and passes only 2: that run must have failed
check "a floor above the count fails even with the record" 1 "" "fewer than the floor of 3"

before="$(sort -u "$tmp/nonces" | wc -l | tr -d ' ')"
standin "${passing}lute-gate: done NONCE
"
gated
gated
after="$(sort -u "$tmp/nonces" | wc -l | tr -d ' ')"
if [ $((after - before)) -eq 2 ]; then
  echo "ok    every run gets a nonce of its own"
else
  echo "FAIL  every run gets a nonce of its own ($before, then $after distinct)"
  failures=$((failures + 1))
fi

# which runs the launcher gates
for yes in "run scripts/lute-tests.luau" "run ./scripts/lute-tests.check.luau" "run lute-tests.luau --neoc x" \
  "scripts/lute-tests.luau --neoc x" "run --profile scripts/lute-tests.luau" "--profile scripts/lute-tests.check.luau" \
  "run --profile --frequency 1000 scripts/lute-tests.luau" "run scripts/lute-tests" "run scripts/lute-tests.luau/" \
  "run some.luau scripts/lute-tests.luau" "run scripts/lute-tests.check/" "run scripts/lute-tests.luau --json -h" \
  "run scripts/lute-tests.luau --version" "pkg run scripts/lute-tests.luau" "run scripts/lute-paired.luau" "scripts/lute-paired.luau --neoc x" "run scripts/lute-paired"; do
  # shellcheck disable=SC2086
  if lute_gate_applies $yes; then echo "ok    gated: $yes"; else echo "FAIL  not gated: $yes"; failures=$((failures + 1)); fi
done
for no in "run some.luau" "--version" "run scripts/lute-tests.luau.bak" "run --help scripts/lute-tests.luau" "-h scripts/lute-tests.luau" \
  "run scripts/lute-tests.fixtures" "lint scripts/lute-tests.luau" "check scripts/lute-tests.luau" \
  "compile scripts/lute-tests.luau" "pkg install scripts/lute-tests.luau" "run scripts/lute-paired.test.luau" "run scripts/lute-paired.luau.bak" ""; do
  # shellcheck disable=SC2086
  if lute_gate_applies $no; then echo "FAIL  gated: $no"; failures=$((failures + 1)); else echo "ok    not gated: $no"; fi
done

# Every way of naming the script reaches the check, through the launcher's own dispatch: a stand-in that prints no record
# (a run cut short, exit 0) fails for each form, and a plain Lute run is exec'd untouched.
standin $'PASS  std/a.test.luau\n'
for form in "run scripts/lute-tests.luau" "scripts/lute-tests.luau" "run --profile scripts/lute-tests.luau" "run scripts/lute-tests.check.luau" \
  "run --profile --frequency 1000 scripts/lute-tests.luau" "run scripts/lute-tests" "run scripts/lute-tests.luau/"; do
  dstatus=0
  # shellcheck disable=SC2086
  (lute_dispatch "$stand" $form >"$tmp/out" 2>"$tmp/err") || dstatus=$?
  if [ "$dstatus" = 1 ] && grep -q "completion record" "$tmp/err"; then
    echo "ok    the launcher gates: $form"
  else
    echo "FAIL  the launcher did not gate: $form (status $dstatus)"
    failures=$((failures + 1))
  fi
done
standin $'plain output\n' 7
dstatus=0
(lute_dispatch "$stand" run some.luau >"$tmp/out" 2>"$tmp/err") || dstatus=$?
if [ "$dstatus" = 7 ] && [ "$(cat "$tmp/out")" = "plain output" ] && ! grep -q -- "--nonce" "$tmp/argv-$n"; then
  echo "ok    any other script is run as Lute runs it, with no nonce and its own status"
else
  echo "FAIL  a plain run was changed (status $dstatus)"
  failures=$((failures + 1))
fi

standin $'usage: lute run <script>\n' 0
dstatus=0
(lute_dispatch "$stand" run --help scripts/lute-tests.luau >"$tmp/out" 2>"$tmp/err") || dstatus=$?
if [ "$dstatus" = 0 ] && [ "$(cat "$tmp/out")" = "usage: lute run <script>" ] && ! grep -q -- "--nonce" "$tmp/argv-$n"; then
  echo "ok    run --help scripts/lute-tests.luau passes straight through, ungated"
else
  echo "FAIL  --help was gated (status $dstatus)"
  failures=$((failures + 1))
fi

# A signal to the launcher reaches Lute and leaves no capture file: the stand-in sleeps, the launcher is sent TERM.
mkdir "$tmp/captures"
sleeper="$tmp/sleeper"
printf '#!/bin/sh\necho $$ > "%s/sleeper.pid"\nexec sleep 30\n' "$tmp" >"$sleeper"
chmod +x "$sleeper"
TMPDIR="$tmp/captures" LUTE_SH_FUNCTIONS_ONLY=1 sh -c ". \"$launcher\"; lute_dispatch \"$sleeper\" run scripts/lute-tests.luau" >/dev/null 2>&1 &
launcher_pid=$!
for _ in $(seq 1 100); do
  [ -s "$tmp/sleeper.pid" ] && break
  sleep 0.1
done
sleeper_pid="$(cat "$tmp/sleeper.pid" 2>/dev/null || true)"
kill -TERM "$launcher_pid" 2>/dev/null || true
cstatus=0
wait "$launcher_pid" || cstatus=$?
gone=1
if [ -n "$sleeper_pid" ] && kill -0 "$sleeper_pid" 2>/dev/null; then
  gone=0
  kill -KILL "$sleeper_pid" 2>/dev/null || true
fi
if [ -n "$sleeper_pid" ] && [ "$gone" = 1 ] && [ "$cstatus" = 143 ] && [ -z "$(ls -A "$tmp/captures")" ]; then
  echo "ok    a TERM to the launcher stops Lute and removes the capture file (status $cstatus)"
else
  echo "FAIL  a TERM to the launcher: lute pid '${sleeper_pid}' gone=$gone, status $cstatus, captures: $(ls "$tmp/captures")"
  failures=$((failures + 1))
fi

if [ "$failures" -gt 0 ]; then
  echo "$failures check(s) failed"
  exit 1
fi
echo "all checks pass"
