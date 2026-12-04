#!/usr/bin/env bash
set -euo pipefail
if [ "$#" -lt 2 ] || [ "$(uname -s)" != Darwin ]; then
    echo 'Usage on macOS: heap-macos.sh NEW_CAPTURE_DIRECTORY COMMAND [ARG ...]' >&2
    exit 2
fi
folder=$1
shift
mkdir -p "$(dirname "$folder")"
mkdir "$folder"
status=0
MallocStackLogging=1 /usr/bin/leaks --noContent --outputGraph="$folder/heap.memgraph" --atExit -- "$@" > "$folder/leaks.txt" 2>&1 || status=$?
if [ -f "$folder/heap.memgraph" ]; then
    /usr/bin/heap -s "$folder/heap.memgraph" > "$folder/heap.txt"
    echo "Heap summary: $folder/heap.txt"
else
    cat "$folder/leaks.txt" >&2
    exit 1
fi
exit "$status"
