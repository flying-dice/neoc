#!/bin/sh
# Stands in for a neoc that ignores SIGTERM and leaves a process holding its output: the scoreboard must still end
# the run, by SIGKILL and by not waiting on the pipes past a grace. When LUTE_TESTS_STUBBORN_PIDS names a file, its
# process id is appended there, so the scoreboard's check can see that the run was really ended.
trap '' TERM
if [ -n "${LUTE_TESTS_STUBBORN_PIDS-}" ]; then
  echo "$$" >>"$LUTE_TESTS_STUBBORN_PIDS"
fi
sleep 15 &
wait
