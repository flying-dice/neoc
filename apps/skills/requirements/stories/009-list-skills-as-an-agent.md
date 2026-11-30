---
type: story
importance: "Must have"
---

# List skills as an agent

As an agent, I want to list the skills I can be given, so that I can choose one that fits my task.

## Acceptance criteria

- The list returns each skill's name and description, sorted by name.
- A skill with no description returns an empty description.
- The operation changes nothing.

## Related

- Design: [Agent skills](../designs/001-agent-skills.md)
- Decision: [Keep agent access read-only](../decisions/001-keep-agent-access-read-only.md)
