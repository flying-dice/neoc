#!/usr/bin/env bash
# The benchmark calls this outside the k6 workload, before pausing either runtime.
set -euo pipefail
destination=$1
shift
# The inner command expands metric names inside the container.
# shellcheck disable=SC2016
"$@" exec -T "$NEOC_MEASURED_RUNTIME" sh -ec '
    for metric in cpu.max cpuset.cpus.effective cpu.stat memory.max memory.current memory.peak memory.events io.stat cpu.pressure memory.pressure io.pressure; do
        if [ -r "/sys/fs/cgroup/$metric" ]; then
            echo "[$metric]"
            cat "/sys/fs/cgroup/$metric"
        fi
    done' > "$destination"
