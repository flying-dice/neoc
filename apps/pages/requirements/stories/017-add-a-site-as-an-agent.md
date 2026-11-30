---
type: story
importance: "Must have"
---

# Add a site as an agent

As an agent, I want to publish a folder as a site, so that I can make what I produced readable on the person's network.

## Acceptance criteria

- The operation takes a name, a folder, an optional port and optional hostnames, and returns {added: true, server}.
- The site is on from the start.
- Every refusal in the add form applies in the same words, as one plain sentence, and nothing is added.
- A missing name, folder, or both port and hostnames is refused with its own sentence.
- A Docker problem does not fail the call; it is in the returned server's problem.
- The call returns before the server has been rebuilt; the site is served when the server's state is running.

## Related

- Design: [Agent sites](../designs/001-agent-sites.md)
- Decision: [Agents list, add and remove sites, and nothing more](../decisions/001-agents-list-add-and-remove-only.md)
- Decision: [Agents get a site that is on, and Docker problems are reported, not raised](../decisions/009-agents-get-a-site-that-is-on.md)
- Decision: [A site needs a port, a hostname or both](../decisions/004-a-site-needs-a-port-a-hostname-or-both.md)
- Decision: [Ask about folders only on this machine's Docker](../decisions/007-ask-about-folders-only-on-this-machines-docker.md)
