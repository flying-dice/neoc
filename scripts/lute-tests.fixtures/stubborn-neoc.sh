#!/bin/sh
# Stands in for a neoc that ignores SIGTERM and leaves a process holding its output: the scoreboard must still end
# the run, by SIGKILL and by not waiting on the pipes past a grace. When LUTE_TESTS_STUBBORN_PIDS names a file, its
# process id is appended there, so the scoreboard's check can see that the run was really ended.
#
# Only a run of tests/lute/hang.test is stubborn. Any other file the scoreboard starts is one that must NOT start after
# a run could not be ended, so it does what tests/lute/hang_next.test.luau does when it runs: it writes a marker to the
# file LUTE_TESTS_NEXT_MARKER names, and passes.
case "$*" in
  *tests/lute/hang.test*) ;;
  *)
    if [ -n "${LUTE_TESTS_NEXT_MARKER-}" ]; then
      echo "ran" >"$LUTE_TESTS_NEXT_MARKER"
    fi
    exit 0
    ;;
esac
trap '' TERM
if [ -n "${LUTE_TESTS_STUBBORN_PIDS-}" ]; then
  echo "$$" >>"$LUTE_TESTS_STUBBORN_PIDS"
fi
sleep 15 &
wait
