---
type: story
importance: "Must have"
---

# Browse containers

As a person running Docker, I want to see every container, grouped by Compose stack, with its state at a glance, so that I know what is running without opening anything.

## Acceptance criteria

- The sidebar lists All Containers with a count, each Compose stack by name with its count, and Images, Volumes and Networks with counts.
- Choosing All Containers or a stack lists its containers sorted by name (natural order, ignoring case).
- Each row shows a state indicator, the name, the image, the status and the published ports.
- The state indicator is a shape as well as a colour: running, restarting, paused, stopped and never-started are five distinct glyphs.
- A port published on IPv4 and IPv6 appears once, as `8080→80/tcp`; an unpublished port appears as `80/tcp`.
- A line above the list says how many containers there are and how many are running.
- With no containers, the list says so and offers New Container.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Sidebar, list and inspector, collapsing to a stack](../decisions/005-sidebar-list-inspector-that-collapses.md)
- Decision: [Read everything live; keep only recipes](../decisions/006-read-everything-live.md)
- Decision: [Start and stop from the row, without asking](../decisions/009-start-and-stop-from-the-row.md)
