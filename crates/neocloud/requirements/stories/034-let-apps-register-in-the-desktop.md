---
type: story
importance: "Should have"
---

# Let apps register in the desktop

As an app developer, I want to put my app in the desktop's shared registry, so that it appears as a window in the NeoCloud desktop.

## Acceptance criteria

- The desktop app owns a `registry` KV namespace shared with all apps; an app writes an entry (title, URL) through its allowlisted `kv://<desktop>/registry` URI.
- An entry appears in the desktop within 5 seconds.
- An app can deploy while the desktop is absent and handle an unavailable registry when it tries to import the URI.

**Status today:** criteria 1, 3 met; criterion 2 partly met (that is the desktop's own refresh; nothing in NeoCloud sets it).

Evidence from the code: (1) the platform side is checked by the registry acceptance tests; the desktop app itself is in its own repository and was not read.

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
