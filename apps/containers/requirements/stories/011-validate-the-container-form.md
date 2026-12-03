---
type: story
importance: "Must have"
---

# Validate the container form

As a person filling in the form, I want to be told exactly what is wrong, beside where it is wrong, so that I can fix it first time.

## Acceptance criteria

- The image is required; it is at most 512 characters and is a valid reference.
- A name starts with a letter or digit, uses letters, digits, “.”, “_” and “-”, and has at least 2 characters; the message says all of that. A name in use is named.
- Command and entrypoint are split as a shell would; an unclosed quote and a NUL character are refused.
- Variable and label names are not empty and contain no “=” or space.
- A container port is 1 to 65535; a host port is 1 to 65535 or empty; a host address is an IPv4 or IPv6 address; the same host port twice (same protocol) is refused.
- A bind source and a mount target are whole paths; a volume name follows the name rule; two mounts at one target are refused.
- A network is required, the restart policy is one of four, retries (shown, and checked, only for on-failure) is a whole number or empty, and the working folder is absolute.
- A message names its row among the filled rows (“Port 2 of 3: …”) and appears as a footer under its group.
- Only the field at fault is red; the other fields of the group stay normal.
- An empty required field is not an error message; it only keeps Create unavailable.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Field errors beside the field; Docker refusals in a banner](../decisions/008-field-errors-beside-the-field.md)
