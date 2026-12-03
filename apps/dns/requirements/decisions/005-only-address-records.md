---
type: decision
decided_on: 2026-11-30
---

# Only address records

The product holds a name, one IPv4 or IPv6 address, and whether to answer for everything under the name. It does not hold other record kinds (CNAME, MX, TXT, reverse), time to live values or zones.

## Rationale

The brief for this product is to give the machines at home a name. Judgement: more record kinds would add decisions and screens the objective does not need. See the open question.

## Related

- Story: [Add a name](../stories/004-add-a-name.md)
- Story: [Browse names](../stories/003-browse-names.md)
- Design: [DNS window](../designs/002-dns-window.md)
