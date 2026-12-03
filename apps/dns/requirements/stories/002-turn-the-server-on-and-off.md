---
type: story
importance: "Must have"
---

# Turn the server on and off

As the person who runs my home network, I want a switch that turns the DNS server on and off, so that I can start answering names or stop without losing what I set up.

## Acceptance criteria

- Turning the switch on makes the server answer and the status becomes Answering on port N.
- Turning it off stops the server; Names, Settings and the chosen Docker are all still there when it is turned on again.
- While the change is in progress the status says Working or Turning off and the switch is disabled until it ends.
- With Docker unreachable the switch is replaced by an explanation and a way to connect (story 010).
- Turning the server off asks no confirmation.

## Related

- Design: [DNS window](../designs/002-dns-window.md)
- Decision: [Names and settings outlive the server](../decisions/002-names-and-settings-outlive-the-server.md)
- Decision: [The switch does not ask, and Delete offers Undo instead of asking](../decisions/009-the-switch-and-the-delete-button-do-not-ask.md)
