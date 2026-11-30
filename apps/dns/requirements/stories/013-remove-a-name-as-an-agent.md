---
type: story
importance: "Must have"
---

# Remove a name as an agent

As an agent, I want to remove a name, or one of its addresses, so that a machine that has gone stops being answered for.

## Acceptance criteria

- Remove takes a name and, optionally, an address; with only a name every address of that name goes, with both only that pair.
- Matching ignores case.
- The result says how many records were removed.
- A name or pair that is not held is refused with "There is no such record."
- A window open on a removed record returns to the list.

## Related

- Design: [Agent DNS](../designs/001-agent-dns.md)
- Decision: [Agents manage names only](../decisions/001-agents-manage-names-only.md)
