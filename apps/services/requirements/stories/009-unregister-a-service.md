---
type: story
importance: "Must have"
---

# Unregister a service

As a person retiring a service, I want to remove it from the service manager, so that it no longer starts.

## Acceptance criteria

- Unregister asks first: “Unregister “name”? The service is removed from the service manager and stops starting. The program it ran is kept.”
- Cancel leads and the destructive answer is red and trailing.
- On success the service leaves the list, the detail closes and the counts update.
- A refusal leaves the service in place and says why on its detail.

## Related

- Design: [Services window](../designs/002-services-window.md)
- Decision: [A refused change leaves the service as it was](../decisions/004-a-refused-change-leaves-the-service-as-it-was.md)
- Decision: [Never raise administrator rights](../decisions/008-never-raise-administrator-rights.md)
