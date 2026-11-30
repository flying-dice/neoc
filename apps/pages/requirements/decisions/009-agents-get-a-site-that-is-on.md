---
type: decision
decided_on: 2026-11-30
---

# Agents get a site that is on, and Docker problems are reported, not raised

A site added by an agent is on from the start. If Docker or the server has a problem, the operation still succeeds and the problem is in the returned server. Listing never fails because of Docker.

## Rationale

An agent that publishes wants it served. A failure in a layer the agent cannot repair is information, not a reason to lose the site's setup. Judgement.

## Related

- Story: [List sites as an agent](../stories/016-list-sites-as-an-agent.md)
- Story: [Add a site as an agent](../stories/017-add-a-site-as-an-agent.md)
- Design: [Agent sites](../designs/001-agent-sites.md)
