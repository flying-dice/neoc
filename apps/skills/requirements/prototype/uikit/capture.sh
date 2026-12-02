#!/bin/bash
# Renders the Skills design images and layout dumps from the UIKit reference app on iOS 18 simulators.
#
#   capture.sh <out-dir> [states]          states: comma-separated names from designStates (default: the handover's set)
#
# Environment: PAD and PHONE (simulator UDIDs on an iOS 18.x runtime: iPad Pro 13-inch (M4) and iPhone 16 Pro),
# BUILD (derived data folder, default <out-dir>/build), DEVICES (default "pad phone"), APPEARANCES (default
# "light dark"), SKIP_BUILD=1 to reuse the last build. The simulators must be booted and are left booted.
#
# For each device, appearance and state it launches the app with `-state <name>` (landscape states with
# `-orientation landscape`), waits for the app to write its layout dump (SKILLS_DUMP) and the `.ready` marker, then
# takes `xcrun simctl io screenshot`. The status bar is overridden to 9:41 with full bars; the time is passed as an ISO
# date so the iPad's date is pinned too. Writes <out>/skills-<device>-<state>-<appearance>.png and, from the light run,
# <out>/skills-<device>-<state>.dump.json. Nothing is tapped or typed: every state comes from the launch argument.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
[ -n "${1:-}" ] || { echo "usage: capture.sh <out-dir> [states]"; exit 2; }
OUT=$(mkdir -p "$1" && cd "$1" && pwd)
BUILD=${BUILD:-$OUT/build}
BUNDLE=dev.vos.skills-reference
DEFAULT_PAD="main source file nofm list-tag search-none empty loading loadfail menu copied editor editor-preview editor-refused editor-overlimit editor-discard newskill newskill-error newfile-error rename delete-skill delete-file longcontent longcontent-source longcontent-code landscape automatic touch-highlight-file"
DEFAULT_PHONE="main source file nofm library list list-tag search-none empty loading loadfail menu copied editor editor-preview editor-refused editor-overlimit editor-discard newskill newskill-error newfile-error rename delete-skill delete-file longcontent longcontent-source longcontent-code longcontent-list landscape touch-highlight-file"
STATUS_BAR=(--time 2026-11-29T09:41:00.000Z --batteryState charged --batteryLevel 100 --wifiBars 3 --cellularBars 4)

if [ "${SKIP_BUILD:-}" != 1 ]; then
  (cd "$HERE" && xcodegen generate >/dev/null && \
   xcodebuild -project SkillsReference.xcodeproj -scheme Skills -sdk iphonesimulator -configuration Debug \
     -destination 'generic/platform=iOS Simulator' -derivedDataPath "$BUILD" CODE_SIGNING_ALLOWED=NO build > "$OUT/build.log" 2>&1) \
    || { grep -E "error:" "$OUT/build.log" | head -20; echo "BUILD FAILED"; exit 1; }
fi
APP="$BUILD/Build/Products/Debug-iphonesimulator/Skills.app"

capture_device() {
  local device=$1 udid=$2 states=$3
  xcrun simctl bootstatus "$udid" -b >/dev/null
  xcrun simctl status_bar "$udid" override "${STATUS_BAR[@]}"
  xcrun simctl install "$udid" "$APP"
  for appearance in ${APPEARANCES:-light dark}; do
    xcrun simctl ui "$udid" appearance "$appearance"
    for state in $states; do
      local dump="$OUT/.tmp-$device-$state-$appearance.json"
      rm -f "$dump" "$dump.ready"
      local extra=()
      [ "$state" = landscape ] && extra=(-orientation landscape)
      SIMCTL_CHILD_SKILLS_DUMP="$dump" xcrun simctl launch --terminate-running-process "$udid" "$BUNDLE" -state "$state" ${extra[@]+"${extra[@]}"} >/dev/null
      local waited=0
      while [ ! -f "$dump.ready" ] && [ $waited -lt 150 ]; do sleep 0.1; waited=$((waited + 1)); done
      if [ ! -f "$dump.ready" ]; then echo "[$device] $state $appearance: TIMED OUT"; continue; fi
      sleep 0.3
      xcrun simctl io "$udid" screenshot --type=png "$OUT/skills-$device-$state-$appearance.png" >/dev/null 2>&1
      if [ "$appearance" = light ]; then mv "$dump" "$OUT/skills-$device-$state.dump.json"; else rm -f "$dump"; fi
      rm -f "$dump.ready"
      echo "[$device] $state $appearance"
    done
  done
  xcrun simctl terminate "$udid" "$BUNDLE" 2>/dev/null
  xcrun simctl ui "$udid" appearance light
}

for device in ${DEVICES:-pad phone}; do
  if [ "$device" = pad ]; then udid=${PAD:?set PAD}; states=${2:-$DEFAULT_PAD}; else udid=${PHONE:?set PHONE}; states=${2:-$DEFAULT_PHONE}; fi
  capture_device "$device" "$udid" "${states//,/ }" &
done
wait
echo "done: $(ls "$OUT"/*.png 2>/dev/null | wc -l | tr -d ' ') images, $(ls "$OUT"/*.dump.json 2>/dev/null | wc -l | tr -d ' ') dumps"
