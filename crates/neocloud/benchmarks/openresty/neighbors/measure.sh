#!/usr/bin/env bash
# Runs run.sh and its report with the Luau tooling:
#
#   measure.sh [run.sh arguments]                          this checkout's run.sh
#   NEIGHBOR_SOURCE=<neighbors folder> measure.sh ...      another checkout's run.sh (a replay of an accepted revision)
#
# run.sh is hashed into the accepted references as a fixture, so it stays byte for byte as it was and still ends with
# `python3 "$here/report.py" ...`. This wrapper puts a `python3` on PATH that hands that one call to the folder's
# report.luau (run on this checkout's pinned Lute), or to the real python3 when the folder still has a report.py (a
# revision from before the port), and refuses anything else.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
source_dir=${NEIGHBOR_SOURCE:-$here}
real_python=$(command -v python3 || true)
shim=$(mktemp -d)
trap 'rm -rf "$shim"' EXIT
cat > "$shim/python3" <<SHIM
#!/usr/bin/env bash
script=\${1:-}
case "\$script" in
    */report.py)
        luau="\${script%.py}.luau"
        shift
        if [ -f "\$luau" ]; then exec "$root/scripts/lute.sh" run "\$luau" "\$@"; fi
        if [ -n "$real_python" ]; then exec "$real_python" "\${script}" "\$@"; fi
        ;;
esac
echo "python3 is not available to the benchmark: the tooling is Luau" >&2
exit 2
SHIM
chmod +x "$shim/python3"
PATH="$shim:$PATH" "$source_dir/run.sh" "$@"
