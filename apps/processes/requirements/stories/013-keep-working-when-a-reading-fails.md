---
type: story
importance: "Must have"
---

# Keep working when a reading fails

As a person with a machine under strain, I want the last good reading to stay on screen when a new one fails, so that I am not left with a blank window.

## Acceptance criteria

- A failed reading shows "This machine could not be measured." and says the last reading is still shown.
- The list, inspector and overview keep their last good values; the list caption says "Showing the last reading".
- The next good reading replaces the readings whole and clears the message.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
- Decision: [Keep the last good reading when a reading fails](../decisions/009-keep-the-last-good-reading.md)
