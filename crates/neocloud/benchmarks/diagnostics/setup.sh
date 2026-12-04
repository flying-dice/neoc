#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
if ! command -v samply >/dev/null; then
    case "$(uname -s)" in
        Darwin) brew install samply ;;
        Linux) cargo install --locked samply --version 0.13.1 ;;
        *) echo 'Native sampling is supported on macOS and Linux.' >&2; exit 2 ;;
    esac
fi
docker compose -f "$here/compose.yaml" up -d
curl --retry 12 --retry-all-errors --retry-delay 1 -fsS http://127.0.0.1:16686/api/v3/services >/dev/null
(cd "$here" && cargo build --profile profiling -p neoc -p neocloud)
samply --version
echo 'Jaeger is available at http://127.0.0.1:16686/'
