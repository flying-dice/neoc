#!/bin/sh
# The CI image's entry point: `docker run … <image> <script.luau> [args...]` runs that script of the mounted checkout on
# its pinned Lute (scripts/lute.sh run).
#
# tooling/ci/run.sh runs the container as the caller's user, whose UID the image does not know (a GitHub runner's 1001).
# Programs that look themselves up refuse an unnamed user: PostgreSQL's initdb, for one. So the user gets an entry in
# /etc/passwd (which the image leaves writable for this) before anything runs.
set -eu
uid=$(id -u)
if [ "$uid" != 0 ] && ! getent passwd "$uid" >/dev/null 2>&1; then
  printf 'ci:x:%s:%s:CI:%s:/bin/bash\n' "$uid" "$(id -g)" "${HOME:-/tmp}" >>/etc/passwd
fi
exec scripts/lute.sh run "$@"
