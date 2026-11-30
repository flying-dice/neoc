#!/usr/bin/env bash
# Render every design image from the Swift prototype (never from anything else).
#
# Usage: capture.sh <Prototype.swift> <out-dir> <prefix>
#   MAIN_KEYS   keys typed for the main state (default: none), e.g. '2+3*4='
#   STATES      extra states as "name:keys" pairs, shown at the phone and the minimum size
#               e.g. STATES="entering:2+ error:8/0= long:9999999999999999"
#   DEVICES     "name:WxH" pairs (default: the vault's device list)
#   MIN         the minimum supported size, WxH (default 320x480)
# Writes <out-dir>/<prefix>-<device>-<light|dark>.png for the main state at every device and the minimum size, and
# <prefix>-<iphone|min>-<state>-<light|dark>.png for each extra state. Needs macOS with the Swift toolchain; the
# prototype must support --render --size --appearance --keys (see Calculator.swift for the pattern).
set -euo pipefail
src=${1:?prototype .swift file}; out=${2:?output directory}; prefix=${3:?file name prefix}
devices=${DEVICES:-"iphone:393x852 iphone-landscape:852x393 ipad-mini:744x1133 ipad-11:834x1194 ipad-13:1032x1376"}
min=${MIN:-320x480}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
mkdir -p "$out"
swiftc -parse-as-library -swift-version 5 -O "$src" -o "$scratch/proto"
render() { # name size keys mode
  "$scratch/proto" --render "$out/$1.png" --size "$2" --keys "$3" --appearance "$4"
  echo "$out/$1.png"
}
for mode in light dark; do
  for d in $devices; do render "$prefix-${d%%:*}-$mode" "${d#*:}" "${MAIN_KEYS:-}" $mode; done
  render "$prefix-min-$mode" "$min" "${MAIN_KEYS:-}" $mode
  for s in ${STATES:-}; do
    render "$prefix-iphone-${s%%:*}-$mode" 393x852 "${s#*:}" $mode
    render "$prefix-min-${s%%:*}-$mode" "$min" "${s#*:}" $mode
  done
done
