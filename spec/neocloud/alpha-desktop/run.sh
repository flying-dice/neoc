#!/usr/bin/env bash
# Run the Alpha A7 whole-desktop gate in WSL/Linux. Unique root under /tmp, evidence under F:/neoc-alpha/evidence/alpha-desktop.
#   run.sh <id> [--frozen] [gate.py args...]
#     --frozen  first copy the WHOLE spec/neocloud tree and the two candidate binaries to a read-only /tmp/neoc-alpha-freeze-* folder,
#               verify the copies byte for byte, and run the gate from that copy (the live tree may keep changing).
# Environment (operator test env; no real credentials): NEOCLOUD_POSTGRES_DIR, LD_PRELOAD. An existing report id is refused.
set -u
id=${1:?usage: run.sh <id> [--frozen] [gate args]}; shift
frozen=0
if [ "${1:-}" = "--frozen" ]; then frozen=1; shift; fi
here=$(cd "$(dirname "$0")" && pwd)
spec=$(dirname "$here")
ev=${EVIDENCE:-/mnt/f/neoc-alpha/evidence/alpha-desktop}
mkdir -p "$ev"
if [ -e "$ev/report-$id.json" ] || [ -e "$ev/run-$id.stdout" ]; then echo "evidence id $id already exists in $ev: choose a new id" >&2; exit 2; fi
ts=$(date +%s)
root=/tmp/neoc-alpha-alpha-desktop-$id-$ts
pin=/mnt/f/neoc-alpha/evidence/pinned-downloads
hy=${HYPER:-/mnt/f/neoc-alpha/evidence/a3-hyper-published/neoc-hyper-0.1.0-x86_64-unknown-linux-gnu.tar.gz}
nc=${NEOCLOUD:-/tmp/neoc-alpha-coordinator-target/debug/neocloud}
no=${NEOC:-/tmp/neoc-alpha-coordinator-target/debug/neoc}
# the node's loopback port: PORT if given, else the first one in 18177..18199 that nothing listens on now (another test may hold 18177)
if [ -z "${PORT:-}" ]; then
  for p in $(seq 18177 18199); do ss -ltn | grep -q ":$p " || { PORT=$p; break; }; done
fi
[ -n "${PORT:-}" ] || { echo "no free loopback port in 18177..18199" >&2; exit 2; }
# the Docker daemon the Pages slice pins (it would otherwise read the CLI's current context)
export PAGES_TEST_DOCKER_HOST=${PAGES_TEST_DOCKER_HOST:-unix:///var/run/docker.sock}
export NEOCLOUD_POSTGRES_DIR=${NEOCLOUD_POSTGRES_DIR:-/tmp/neoc-alpha-postgres}
export LD_PRELOAD=${LD_PRELOAD:-/usr/lib/x86_64-linux-gnu/libstdc++.so.6}
extra=()
gate=$here/gate.py
if [ $frozen = 1 ]; then
  fz=/tmp/neoc-alpha-freeze-$id-$ts
  mkdir -p "$fz/spec" "$fz/bin"
  cp -r "$spec" "$fz/spec/neocloud"
  find "$fz/spec" -name __pycache__ -prune -exec rm -rf {} +
  # the candidate binaries: the live sha256 is taken before and after the copy and must equal the copy's
  live_nc=$(sha256sum "$nc" | cut -d' ' -f1); live_no=$(sha256sum "$no" | cut -d' ' -f1)
  cp "$nc" "$fz/bin/neocloud"; cp "$no" "$fz/bin/neoc"
  [ "$(sha256sum "$fz/bin/neocloud" | cut -d' ' -f1)" = "$live_nc" ] && [ "$(sha256sum "$fz/bin/neoc" | cut -d' ' -f1)" = "$live_no" ] || { echo "binary copy differs" >&2; exit 2; }
  [ "$(sha256sum "$nc" | cut -d' ' -f1)" = "$live_nc" ] || { echo "the live neocloud binary changed while it was copied" >&2; exit 2; }
  # the copy equals the live tree it was taken from, or the live tree moved while copying (then this freeze is unusable)
  (cd "$spec" && find . -name __pycache__ -prune -o -type f -print | sort | xargs sha256sum) > "$ev/freeze-$id.live.sha256"
  (cd "$fz/spec/neocloud" && find . -type f -print | sort | xargs sha256sum) > "$ev/freeze-$id.manifest.sha256"
  cmp -s "$ev/freeze-$id.live.sha256" "$ev/freeze-$id.manifest.sha256" || { echo "the live spec tree changed while it was copied: take a new freeze" >&2; exit 2; }
  chmod -R a-w "$fz"
  echo "freeze=$fz tree_sha256=$(sha256sum "$ev/freeze-$id.manifest.sha256" | cut -d' ' -f1) neocloud=$live_nc neoc=$live_no" | tee "$ev/freeze-$id.txt"
  gate=$fz/spec/neocloud/alpha-desktop/gate.py
  nc=$fz/bin/neocloud; no=$fz/bin/neoc
  extra=(--frozen-spec --expect-neocloud-sha "$live_nc" --expect-neoc-sha "$live_no")
fi
cd /tmp
python3 -I "$gate" run --root "$root" --binary "$nc" --neoc "$no" \
  --port "$PORT" --hyper-release "$hy" --hyper-sha "$(cut -d' ' -f1 "$hy.sha256")" \
  --pinned "$pin" --template-cache /mnt/f/neoc-alpha/evidence/a7/cache --host-cache /mnt/f/neoc-alpha/evidence/a7-host/cache \
  --pages-cache /mnt/f/neoc-alpha/evidence/a7-pages/upstream --report "$ev/report-$id.json" "${extra[@]}" "$@" \
  >"$ev/run-$id.stdout" 2>"$ev/run-$id.stderr"
code=$?
echo "root=$root port=$PORT hyper=$hy" >>"$ev/run-$id.stdout"
echo "exit=$code" >"$ev/status-$id.txt"
exit $code
