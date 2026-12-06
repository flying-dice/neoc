#!/bin/sh
# Stands in for a neoc that ignores SIGTERM and leaves a process holding its output: the scoreboard must still end
# the run, by SIGKILL and by not waiting on the pipes past a grace.
trap '' TERM
sleep 15 &
wait
