---
type: decision
decided_on: 2026-11-30
---

# Permission requests are answered in the conversation

A permission request is a card in the conversation, at the point where the agent asked, with the options the agent offers. It is not a modal.

## Rationale

While a request waits the agent counts as working: one message at a time, and Stop is offered and marks the request stopped. Only one button is filled (`CTRL-02`): the first option that allows something. The request only makes sense next to what led to it, and a modal would hide that context. The agent knows what choices make sense (allow once, always, refuse), so the app shows what it offers rather than a fixed pair.

## Related

- Story: [Answer a permission request](../stories/011-answer-a-permission-request.md)
- Design: [Agents window](../designs/001-agents-window.md)
