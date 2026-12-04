#!/usr/bin/env bash
set -euo pipefail
if [ "$#" -lt 2 ]; then
    echo 'Usage: cpu.sh NEW_CAPTURE_DIRECTORY COMMAND [ARG ...]' >&2
    exit 2
fi
folder=$1
shift
mkdir -p "$(dirname "$folder")"
mkdir "$folder"
samply --version > "$folder/provenance.txt"
uname -sm >> "$folder/provenance.txt"
samply record --save-only --unstable-presymbolicate --rate 199 --output "$folder/cpu.json.gz" "$@"
echo "Inspect the CPU profile with: samply load \"$folder/cpu.json.gz\""
