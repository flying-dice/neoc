---
type: decision
decided_on: 2026-11-30
---

# Sidebar, list and detail: three columns that collapse to a stack

The first column chooses what to look at (Traces, Logs, or a probe under Try It), the second lists it, the third shows the chosen item. From 900 points wide all three show; from 700 the sidebar hides behind a button; below 700 the columns become a stack with back buttons.

## Rationale

Reading telemetry is comparing: a person scans a list for the call that failed, opens it, and wants the list to stay in view. Three columns keep the list and the detail side by side. Narrow windows show one column at a time so every function stays available. This follows the vos split-view rules and the iPadOS pattern for Settings, Mail and Files (Judgement).

## Related

- Story: [Browse traces](../stories/001-browse-traces.md)
- Story: [Browse logs](../stories/008-browse-logs.md)
- Design: [Telemetry window](../designs/002-telemetry-window.md)
