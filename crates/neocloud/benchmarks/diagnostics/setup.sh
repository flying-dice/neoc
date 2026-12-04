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
# This upstream launcher verifies the platform-specific Perfetto binary on first use.
if ! command -v trace_processor >/dev/null && [ ! -e "$HOME/.local/bin/trace_processor" ]; then
    launcher=$(mktemp)
    trap 'rm -f "$launcher"' EXIT
    curl --proto '=https' -fsSL \
        https://raw.githubusercontent.com/google/perfetto/f5cb5074e59208ec89c65aeeed53cc9cf6204cd5/tools/trace_processor \
        -o "$launcher"
    printf '%s  %s\n' f4acbe5388d8e5d9f3aac9c509026902a1cf6e50ad0b888bdba9acc12b83d886 "$launcher" | shasum -a 256 -c -
    mkdir -p "$HOME/.local/bin"
    install -m 755 "$launcher" "$HOME/.local/bin/trace_processor"
fi
docker compose -f "$here/compose.yaml" up -d
curl --retry 12 --retry-all-errors --retry-delay 1 -fsS http://127.0.0.1:16686/api/v3/services >/dev/null
(cd "$here" && cargo build --profile profiling -p neoc -p neocloud)
samply --version
echo 'Jaeger is available at http://127.0.0.1:16686/'
