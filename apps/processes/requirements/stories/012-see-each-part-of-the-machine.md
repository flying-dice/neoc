---
type: story
importance: "Should have"
---

# See each part of the machine

As a person tracking down a bottleneck, I want to open each part of the summary, so that I can see its detail.

## Acceptance criteria

- Processor shows the load of each core.
- Load Average shows 1, 5 and 15 minutes, or "This machine did not report any" (no load average on Windows).
- Memory and Swap show used, free and total.
- Disks show used, free and total across all disks.
- Network shows received and sent per second across all interfaces.
- Machine shows architecture, uptime, process count and which ways of ending a program the system offers.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
