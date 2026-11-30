---
type: story
importance: "Should have"
---

# Use Services in a narrow window

As a person with a small window or a phone, I want every function to stay available, so that size never costs me a feature.

## Acceptance criteria

- From 900 points wide the window shows filters, list and detail side by side; from 700 the filters hide behind a button; below 700 it is one column with Back buttons.
- Back buttons name where they go (“Filters”, “All Services”) and fall back to “Back” when the title would not fit.
- Every action and every state in this vault is reachable at 360 by 420.
- Rotating or resizing keeps the open service.

## Related

- Design: [Services window](../designs/002-services-window.md)
- Decision: [Filters, services, service: three columns that collapse to a stack](../decisions/005-filters-services-service-three-columns.md)
