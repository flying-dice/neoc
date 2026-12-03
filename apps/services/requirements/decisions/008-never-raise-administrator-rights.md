---
type: decision
decided_on: 2026-11-30
---

# Never raise administrator rights

When the operating system refuses for lack of rights, the app says so and stops. It does not ask for a password or relaunch itself with higher rights.

## Rationale

Raising rights is a decision for the person and the machine's policy. An app that raised them on its own would be a way around that policy.

## Related

- Story: [Register a service](../stories/007-register-a-service.md)
- Story: [Unregister a service](../stories/009-unregister-a-service.md)
- Story: [Understand a refused or failed change](../stories/010-understand-a-refusal.md)
- Design: [Services window](../designs/002-services-window.md)
