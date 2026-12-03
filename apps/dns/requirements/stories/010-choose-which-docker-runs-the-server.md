---
type: story
importance: "Should have"
---

# Choose which Docker runs the server

As the person who runs my home network, I want to say which Docker runs the server, and to be told plainly when Docker cannot be reached, so that I can fix it without losing my names.

## Acceptance criteria

- When Docker cannot be reached the Overview and Log say so, say that names and settings are kept, and offer an address field with Connect.
- Names and Settings stay usable when Docker cannot be reached.
- Settings > Docker shows which Docker is in use (This machine or an address), its version and the image, and a field to use another; an empty field means this machine.
- An address that cannot be a Docker address is refused with "The address is not one Docker can be reached at." and Connect stays unavailable until it is changed.
- Connecting names the Docker now in use.

## Related

- Design: [DNS window](../designs/002-dns-window.md)
- Decision: [Names and settings stay editable without Docker](../decisions/007-names-and-settings-stay-editable-without-docker.md)
