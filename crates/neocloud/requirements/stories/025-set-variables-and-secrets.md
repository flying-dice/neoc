---
type: story
importance: "Must have"
---

# Set variables and secrets

As an app developer or operator, I want plain variables in the manifest and write-only secrets, so that configuration stays out of code.

## Acceptance criteria

- `neocloud:env` `get` returns a variable, then a secret of that name.
- A secret's value can be set and deleted but never read back through the console, API, CLI or MCP.
- Secrets are stored encrypted with the cluster key.
- `neocloud secret set` takes the value from an argument or from standard input.
- Setting or deleting a secret applies on every node without a new revision.

**Status today:** criteria 1, 2, 3, 4, 5 met (criterion 3: sealed under the cluster key; a single node makes its own on its first start and keeps it in `<data-dir>/cluster.key`, a cluster node given no key stores plain text and warns loudly at start).

Evidence from the code: (1) a secret wins a name clash. (5) loaded apps rebuild.

## Notes

A secret's name is letters, digits, `-` and `_` (48 at most) and its value is not empty. Variables are part of the revision: they are visible in the app's code view, and saving them in the console deploys a new revision.

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
