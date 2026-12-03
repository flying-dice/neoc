---
type: decision
decided_on: 2026-11-30
---

# Registering does not start the service

Registering creates the service stopped and selects it. Starting it is a separate, visible step.

## Rationale

A new background program may be wrong in ways the person has not seen yet. Making Start a deliberate second action avoids running an unchecked program with the machine's rights.

## Related

- Story: [Register a service](../stories/007-register-a-service.md)
- Design: [Services window](../designs/002-services-window.md)
