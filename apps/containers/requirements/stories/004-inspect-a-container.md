---
type: story
importance: "Must have"
---

# Inspect a container

As a person checking a container, I want to see how it was started, so that I can judge whether it is configured as I meant.

## Acceptance criteria

- A Details tab shows the image, the command, the restart policy and the health.
- Details lists ports, mounts (folder or volume, where, read-only or not) and networks, each in its own group.
- Environment variable values are shown as dots until the person chooses Show Values; Hide Values returns them to dots.
- The header names the stack and the health when there are any.
- A container with no ports, mounts or variables says so in that group rather than showing an empty box.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Environment values are hidden until shown](../decisions/010-environment-values-hidden-until-shown.md)
