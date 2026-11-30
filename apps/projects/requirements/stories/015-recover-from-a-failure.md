---
type: story
importance: "Must have"
---

# Recover from a failure

As a person whose action did not work, I want to see why in words and not lose my place, so that I can fix it or try again.

## Acceptance criteria

- A failed action shows a red banner with the reason in one sentence. It clears on the next success.
- If projects cannot load, the sidebar says "Projects Didn't Load" and offers Try Again.
- A page that was deleted elsewhere cannot be saved; the editor says so and keeps the text so I can copy it.
- A refused quick add gives the typed text back.

## Related

- Design: [Projects window](../designs/002-projects-window.md)
- Decision: [Limits apply the same to everyone](../decisions/010-limits-apply-the-same-to-everyone.md)
