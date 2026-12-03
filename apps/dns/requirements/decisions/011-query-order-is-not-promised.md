---
type: decision
decided_on: 2026-11-30
---

# The product does not promise the order upstream servers are asked

The upstream list is shown as a list of servers, not as an order of preference. The product promises only that every name that is not the person's is passed to the upstream servers.

## Rationale

How a DNS server picks among several upstreams depends on its configuration, and the brief does not say the order matters. Showing numbers would claim more than the product decides. See the open question.

## Related

- Story: [Change the port, upstream servers and logging](../stories/007-change-the-port-upstream-servers-and-logging.md)
- Design: [DNS window](../designs/002-dns-window.md)
