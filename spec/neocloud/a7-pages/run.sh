#!/bin/bash
# Run an A7 Pages check in WSL/Linux. The pipeline keeps the check's own exit status through `tee`.
#   run.sh pages <name>   the @neoc/http baseline (9 steps)
#   run.sh hyper <name>   the sealed app with native hyper (14 steps)
# Environment: EVIDENCE (default /mnt/f/neoc-alpha/evidence), TARGET (default /tmp/neoc-alpha-target/debug).
set -u -o pipefail
KIND=${1:?usage: run.sh pages|hyper <name>}
NAME=${2:-$KIND}
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
E=${EVIDENCE:-/mnt/f/neoc-alpha/evidence}
T=${TARGET:-/tmp/neoc-alpha-target/debug}
S=/tmp/neoc-alpha-a7-pages-$KIND-$(date +%s)-$$
export NEOCLOUD_POSTGRES_DIR=${NEOCLOUD_POSTGRES_DIR:-/tmp/neoc-alpha-postgres}
export LD_PRELOAD=${LD_PRELOAD:-/usr/lib/x86_64-linux-gnu/libstdc++.so.6}
mkdir -p "$E/a7-pages"
cd /tmp
case $KIND in
  pages) CMD=(python3 -I "$HERE/pages.py" check --scratch "$S" --cache "$E/a7-pages/upstream" --binary "$T/neocloud" --port 18158) ;;
  hyper) CMD=(python3 -I "$HERE/hyper_pages.py" check --scratch "$S" --cache "$E/a7-pages/upstream" --binary "$T/neocloud" --neoc "$T/neoc"
              --release "$E/a3-hyper-artifact/neoc-hyper-0.1.0-x86_64-unknown-linux-gnu.tar.gz"
              --release-sha 1bb54da5e7732fcd7923b17d533c26acd584360c941a377031ef414850f6811d --port 18159) ;;
  *) echo "unknown kind $KIND" >&2; exit 2 ;;
esac
"${CMD[@]}" --report "$E/a7-pages/report-$NAME.json" 2>&1 | tee "$E/a7-pages/$NAME.log"
status=${PIPESTATUS[0]}
echo "scratch=$S exit=$status"
exit "$status"
