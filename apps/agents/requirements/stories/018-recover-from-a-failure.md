---
type: story
importance: "Must have"
---

# Recover from a failure

As a person using VOS, I want to see what went wrong and what to do, so that a failure does not cost me what I typed.

## Acceptance criteria

- When the lists do not load, a banner says so with Retry.
- A failure on Save appears as one sentence in the footer of the section it concerns; the form stays open and keeps every value.
- A failure on Send appears above the composer as one sentence; the message stays in the transcript.
- Errors are plain sentences without codes and are announced to assistive technology.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [Check the form as you go, and the world on Save](../decisions/007-check-the-form-as-you-go-and-the-world-on-save.md)
