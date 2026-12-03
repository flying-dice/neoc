---
type: story
importance: "Should have"
---

# Remember answers for an archive I cannot modify

As a product engineer who runs a downloaded `.zip` or `.tar.gz`, I want my allow always answers remembered without changing the archive, so that I am not asked on every run, and am asked again if the archive changes.

## Acceptance criteria

- An allow always answer for an archive is written to a per-user trust file keyed by the archive's SHA-256 (`~/.config/neoc/trust/<sha256>.json`, or under `$XDG_CONFIG_HOME`), in the `neoc.json` format.
- A later run of the same archive reads that file and does not ask about the recorded modules.
- A run of a changed archive (different content, so a different SHA-256) asks again.
- The archive file on disk is never modified.
- The prompt names the trust file it will write.
- A trust file that is not valid stops the run with an error that names it; where neither `HOME` nor `XDG_CONFIG_HOME` is set, an archive run stops saying so.

**Status today:** met 1, 2, 3, 4, 5, 6. The last clause of 6 is inferred from the code: an archive is remembered by the trust store, so an archive run needs a folder for it (a folder package and a compiled executable do not).

## Related

- Design: [neoc.json and the per-user trust store](../designs/002-neoc-json-and-trust-store.md)
