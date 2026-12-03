---
type: decision
decided_on: 2026-11-30
---

# Agents list, add and remove sites, and nothing more

Agents can list sites, add a site and remove a site by name. They cannot turn a site on or off, edit one, change the shared port, read the log or connect to another Docker. Those stay with the person.

## Rationale

Publishing and unpublishing is what an agent produces work for. Editing, switching and the shared port change what the person's network can reach in ways they may not expect, and a Docker address decides where files are served from. Starting narrow is easy to widen; the reverse is not. Judgement.

## Related

- Story: [List sites as an agent](../stories/016-list-sites-as-an-agent.md)
- Story: [Add a site as an agent](../stories/017-add-a-site-as-an-agent.md)
- Story: [Remove a site as an agent](../stories/018-remove-a-site-as-an-agent.md)
- Design: [Agent sites](../designs/001-agent-sites.md)
