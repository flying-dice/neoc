#!/usr/bin/env bash
# Build, seal and accept the Hyper slice in one unique scratch folder (Linux or WSL).
#   run.sh <release.tar.gz> <neoc> <neocloud> [port]
# Everything lands under /tmp/neoc-alpha-a6-hyper-run-XXXXXX; the log is <root>/run.log and the report <root>/run/report.json.
set -eu
release=$1 neoc=$2 neocloud=$3 port=${4:-18148}
here=$(cd "$(dirname "$0")" && pwd)
root=$(mktemp -d /tmp/neoc-alpha-a6-hyper-run-XXXXXX)
release_sha=$(cut -d' ' -f1 "$release.sha256")
cd "$here"
{
  echo "root $root"
  python3 -I build.py project --out "$root/project" --release "$release" --sha256 "$release_sha"
  module_sha=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["module_sha256"])' "$root/project/project.json")
  python3 -I build.py seal --project "$root/project/hyper-probe" --neoc "$neoc" --out "$root/dist" --module-sha "$module_sha"
  cmp "$root/dist-1/hyper-probe-0.1.0-linux_x64.app.ntar" "$root/dist-2/hyper-probe-0.1.0-linux_x64.app.ntar"
  set +e
  NEOCLOUD_POSTGRES_DIR=${NEOCLOUD_POSTGRES_DIR:-/tmp/neoc-alpha-postgres} \
  LD_PRELOAD=${LD_PRELOAD:-/usr/lib/x86_64-linux-gnu/libstdc++.so.6} \
    python3 -I acceptance.py --app "$root/dist-1/hyper-probe-0.1.0-linux_x64.app.ntar" --binary "$neocloud" \
      --module-sha "$module_sha" --scratch "$root/run" --port "$port"
  result=$?
  echo "exit $result"
  exit "$result"
} 2>&1 | tee "$root/run.log"
exit "${PIPESTATUS[0]}"
