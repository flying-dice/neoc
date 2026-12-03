---
type: decision
decided_on: 2026-11-30
---

# Layers are named, and drawn with a glyph and a colour

Page, Host and Backend each have a name, a glyph and a colour. The legend, every timeline row and every log say which layer wrote them in words.

## Rationale

The three layer colours are only 1.1 to 1.8 to 1 apart from each other (Measured, see the design), so they cannot carry the meaning by themselves. The glyph and the name do.

## Related

- Story: [See which layer a step ran in](../stories/005-see-which-layer-a-step-ran-in.md)
- Design: [Telemetry window](../designs/002-telemetry-window.md)
