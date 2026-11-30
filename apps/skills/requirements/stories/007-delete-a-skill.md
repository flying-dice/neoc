---
type: story
importance: "Must have"
---

# Delete a skill

As a person using VOS, I want to remove a skill I no longer want, so that agents are not given it.

## Acceptance criteria

- Delete Skill is in the skill's More menu, in red, last.
- It asks with an alert naming the skill and saying that an agent given it earlier keeps its copy; the alert has Cancel and Delete.
- Cancelling changes nothing.
- After deleting, the skill is gone from the list, nothing is selected, and agents asking for it are told there is no skill of that name.

## Related

- Design: [Skills window](../designs/002-skills-window.md)
- Decision: [Agents keep the copy they were given](../decisions/002-agents-keep-the-copy-they-were-given.md)
