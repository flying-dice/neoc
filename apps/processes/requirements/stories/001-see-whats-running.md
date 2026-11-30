---
type: story
importance: "Must have"
---

# See what is running

As a person using this machine, I want to see the programs running on it with how much processor and memory each uses, so that I can tell what is keeping the machine busy.

## Acceptance criteria

- The list shows, for each process: name, PID, user, CPU and memory.
- The list is ordered busiest first by default (CPU), and a count of processes is shown.
- CPU is a percentage of one core and can exceed 100 on a multi-core machine.
- A process whose CPU has not been read twice shows "No CPU yet", and sorts after processes with a reading.
- Before the first reading the list shows "Reading the Machine"; a machine that reports no processes shows "No Processes".
- Memory is shown in plain units (B, KB, MB, GB), at most one decimal.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
- Decision: [Give agents no access to processes](../decisions/001-no-agent-access-to-processes.md)
- Decision: [Busiest first, ties by lower PID](../decisions/007-busiest-first-ties-by-lower-pid.md)
