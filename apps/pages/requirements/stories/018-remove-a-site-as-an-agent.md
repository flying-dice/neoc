---
type: story
importance: "Should have"
---

# Remove a site as an agent

As an agent, I want to unpublish a site by name, so that I can take down what I published.

## Acceptance criteria

- The operation takes a name and returns {removed: count, server}.
- Names match exactly; an unknown name is refused with "There is no such site."
- Every site with that exact name is removed, and the count says how many.
- The folder is untouched.

## Related

- Design: [Agent sites](../designs/001-agent-sites.md)
- Decision: [Agents list, add and remove sites, and nothing more](../decisions/001-agents-list-add-and-remove-only.md)
- Decision: [Removing a site asks first and never touches its folder](../decisions/008-removing-a-site-asks-first.md)
