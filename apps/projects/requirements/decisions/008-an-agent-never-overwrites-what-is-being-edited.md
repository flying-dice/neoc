---
type: decision
decided_on: 2026-11-30
---

# An agent never overwrites what is being edited

When an agent writes a page that the person has open in the editor, the editor keeps the person's text and says an agent changed the page. Save then replaces the agent's version with the person's. Nothing the person has typed is replaced silently.

## Rationale

Agents act at any time, and a person typing must not lose words to a background write. Telling them is enough; merging is out of scope.

## Related

- Story: [See agents' changes arrive](../stories/021-keep-in-step-with-agents.md)
- Story: [Write a page as an agent](../stories/020-write-a-page-as-an-agent.md)
- Story: [Read and write a page](../stories/011-write-a-page.md)
- Design: [Agent projects](../designs/001-agent-projects.md)
- Design: [Projects window](../designs/002-projects-window.md)
