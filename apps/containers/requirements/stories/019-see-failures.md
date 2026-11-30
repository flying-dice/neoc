---
type: story
importance: "Must have"
---

# See why something failed

As a person whose action failed, I want to read what Docker said, so that I know what to change.

## Acceptance criteria

- A refusal appears in a banner at the top of the window with Docker’s words and a Dismiss button.
- The banner is selectable, so the text can be copied.
- The banner opens with one sentence naming what was being done (“Couldn’t start “redis-dev”:”), then Docker’s words unchanged.
- A newer failure replaces an older one; a success does not clear a failure the person has not dismissed.
- The banner is announced to assistive technology.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Field errors beside the field; Docker refusals in a banner](../decisions/008-field-errors-beside-the-field.md)
