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

**Status today:** criteria 1, 2, 3, 4 met.

Evidence from the code: (2) TTL is in seconds (fractions allowed); expired entries are swept every 30 s. (3) 100 entries by default, 1,000 at the most, in key order.

## Notes

No limit on a value's size or on the number of keys is enforced beyond the platform's own limits.

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
