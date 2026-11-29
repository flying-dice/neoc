#!/usr/bin/env bash
# Capture the prototype at an exact device size by rendering it in an iframe inside a larger headless window, then centre-crop.
# Usage: capture.sh <prototype.html> <out.png> <width> <height> <keys> <dark 0|1> [scratch-dir]
#   keys: URL-encoded key presses replayed by the prototype's ?keys= hook (use %2B for +). Empty for none.
set -euo pipefail
PROTO=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); OUT=$2; W=$3; H=$4; KEYS=${5:-}; DARK=${6:-0}
SCRATCH=${7:-$(mktemp -d)}
CHROME=${CHROME:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
WIN_W=$(( W > 520 ? W : 520 )); WIN_H=$(( H + 200 ))
WRAP="$SCRATCH/wrap-$(basename "$OUT" .png).html"; RAW="$SCRATCH/raw-$(basename "$OUT")"
printf '<!doctype html><html><body style="margin:0;display:flex;align-items:center;justify-content:center;height:100vh;background:#fff"><iframe src="file://%s?dark=%s&keys=%s" style="border:0;width:%spx;height:%spx;flex:none"></iframe></body></html>' "$PROTO" "$DARK" "$KEYS" "$W" "$H" > "$WRAP"
"$CHROME" --headless=new --disable-gpu --hide-scrollbars --window-size=$WIN_W,$WIN_H --virtual-time-budget=8000 --screenshot="$RAW" "file://$WRAP" >/dev/null 2>&1
sips -c "$H" "$W" "$RAW" --out "$OUT" >/dev/null
