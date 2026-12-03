---
type: story
importance: "Must have"
---

# Answer a permission request

As a person using VOS, I want to decide what an agent may do when it asks, so that it cannot act on my machine without me.

## Acceptance criteria

- A request appears in the transcript where the agent made it, with its title, the command or detail it concerns, and one button per option the agent offers, in the agent's order.
- Options that allow something are filled; a refusal is plain.
- The first option that allows something is the one filled button; other allowing options are grey and a refusal is plain.
- Choosing replaces that request's buttons with "You chose <option>."; with two requests in the transcript, choosing on one leaves the other waiting.
- A request stays until it is answered, however far the person scrolls or however many items follow it.
- While a request waits the agent counts as working: the composer offers Stop, no message can be sent, and Stop marks the request "Stopped before you answered."
- The request is announced to assistive technology when it appears.
- The request's command is shown whole and scrolls sideways inside its box when it is wider than the card; it is never cut, because the person must be able to read all of it before allowing it; a long title wraps.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [Permission requests are answered in the conversation](../decisions/009-permission-requests-are-answered-in-the-conversation.md)
- Decision: [Long content stays inside its box](../decisions/013-long-content-stays-inside-its-box.md)
