---
type: decision
decided_on: 2026-11-30
---

# The operating system is the source of truth

Services keeps nothing of its own. It shows what the machine's service manager reports, including services other programs registered, and re-reads it.

## Rationale

A copy would drift from the machine, and a person managing services needs the real state. Showing everything also means a person sees services they did not make here.

## Related

- Story: [Browse services](../stories/001-browse-services.md)
- Story: [See changes made elsewhere](../stories/011-see-changes-made-elsewhere.md)
- Story: [Recover when nothing loads](../stories/012-recover-when-nothing-loads.md)
- Design: [Services window](../designs/002-services-window.md)
