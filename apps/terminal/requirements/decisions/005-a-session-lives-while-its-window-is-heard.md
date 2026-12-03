---
type: decision
decided_on: 2026-11-30
---

# A session lives while its window is heard from

A session ends when its window closes, when the host has not heard from the window for 3 minutes, or when the host stops. A reload starts a new session.

## Rationale

Shells left running with nobody attached are a risk and a cost, and a page cannot keep its session across a reload. The 3 minutes is long enough for browsers that throttle background pages to one timer a minute. Hearing from the window at least every 15 seconds keeps a visible window safe. A session is only replaced to make room for a new one after 90 seconds of silence, longer than that throttled timer, and its window then says why.

## Related

- Story: [Leave no shells behind](../stories/008-leave-no-shells-behind.md)
- Story: [Start fresh after a reload](../stories/009-start-fresh-after-a-reload.md)
- Design: [Terminal window](../designs/002-terminal-window.md)
