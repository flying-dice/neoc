---
type: story
importance: "Must have"
---

# See how busy the machine is

As a person wondering why the machine is slow, I want a summary of its load, so that I can see at a glance whether it is the processor, memory, swap or disk.

## Acceptance criteria

- "This Machine" shows usage tiles for processor, memory, swap and disks, each with a figure and a bar.
- CPU and rates need two readings: until then the processor tile says "Needs two readings" and the pane says "CPU needs two readings. It appears after the next refresh."
- A reading the machine does not provide shows "This machine did not report any"; a rate not yet read shows "Not measured yet".
- The summary refreshes at the chosen interval.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
- Decision: [Start every window the same way](../decisions/008-start-every-window-the-same-way.md)
