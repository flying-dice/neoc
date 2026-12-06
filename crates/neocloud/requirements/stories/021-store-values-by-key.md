---
type: story
importance: "Must have"
---

# Store values by key

As an app developer, I want `neocloud:kv` with get, put, delete, list and TTL, so that my app keeps small state across requests and nodes.

## Acceptance criteria

- A value put on one node is read on another straight away.
- A value with a TTL is gone after it expires.
- `list` returns keys by prefix with a limit.
- Values reach the script as handles on one document, not copied into tables.
- A scalar put and get respond within 1.5x of the pinned OpenResty reference for the same operation; above 1.1x it warns. ([decision](../decisions/039-grade-performance-against-the-openresty-reference.md))

**Status today:** criteria 1, 2, 3, 4 met; 5 is graded by the paired `platform-kv` reference lane as the neocloud/OpenResty ratio of the put and the get (fail above 1.5x, warn above 1.1x; currently a known failing criterion, see the [decision](../decisions/039-grade-performance-against-the-openresty-reference.md)), which moves into the features with the module kit's builtin mode.

Evidence from the code: (2) TTL is in seconds (fractions allowed); expired entries are swept every 30 s. (3) 100 entries by default, 1,000 at the most, in key order.

## Notes

No limit on a value's size or on the number of keys is enforced beyond the platform's own limits.

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
