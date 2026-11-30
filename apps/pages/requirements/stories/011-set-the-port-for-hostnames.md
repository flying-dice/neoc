---
type: story
importance: "Must have"
---

# Set the port for hostnames

As a person using VOS, I want to choose the port that hostnames are served on, so that addresses can be plain names.

## Acceptance criteria

- Settings shows "Port" with the current port (80 by default), with Save and Revert below it.
- Save and Revert are unavailable while the field matches the saved port; Save is also unavailable while the port is not valid.
- The port is checked as typed: not a whole number from 1 to 65535 shows the same sentence as the site form.
- A port that is a site's own port is refused with "Port 8081 is the own port of Blog."
- Saving rebuilds the server and addresses show the new port, or none when it is 80; Revert restores the saved value.
- A site cannot take the shared port as its own.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [One shared port for hostnames](../decisions/003-one-shared-port-for-hostnames.md)
- Decision: [Settings change only when saved](../decisions/010-settings-change-only-when-saved.md)
