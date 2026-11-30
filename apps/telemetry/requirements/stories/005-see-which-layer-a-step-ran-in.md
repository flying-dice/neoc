---
type: story
importance: "Should have"
---

# See which layer a step ran in

As a developer, I want to know whether a step ran in the page, the host or the backend, so that I know where to look.

## Acceptance criteria

- A legend names Page, Host and Backend with their colours.
- Each timeline step carries its layer’s glyph and colour.
- The step’s details and a screen reader’s description say the layer in words.
- Layer colours differ by name and glyph as well as colour.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [Layers are named, and drawn with a glyph and a colour](../decisions/006-layers-are-named-and-drawn-with-a-glyph.md)
