---
type: decision
decided_on: 2026-11-30
---

# Names are stored in one form

A name is trimmed, lower-cased and has one trailing dot dropped before it is checked or stored. An address is stored in one spelling: IPv4 as typed (no leading zeros allowed), IPv6 in its shortest form. Names are letters, digits, hyphens and dots, each part up to 63 characters and the whole up to 253; a name with one part (nas) is allowed.

## Rationale

DNS names do not differ by case, so storing one form means NAS.home. and nas.home are the same record, and one spelling of an address means fd00::12 and fd00:0:0:0:0:0:0:12 are the same record, so the duplicate check and removing by address are exact. A leading zero in an IPv4 part is refused because some systems read it as octal. Single-part names are common on home networks.

## Related

- Story: [Add a name](../stories/004-add-a-name.md)
- Story: [Add a name as an agent](../stories/012-add-a-name-as-an-agent.md)
- Design: [DNS window](../designs/002-dns-window.md)
- Design: [Agent DNS](../designs/001-agent-dns.md)
