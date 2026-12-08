---
type: story
importance: "Should have"
---

# Know where neoc keeps what is mine

As a product engineer, a home-lab user or an administrator of a CI machine, I want to know which files neoc writes outside my project and how to point or clear them, so that I can put them on the right disk, keep them in a container and delete them safely.

## Acceptance criteria

- Native libraries from compiled executables are kept at `$XDG_CACHE_HOME/neoc/native/<sha256>/`, else `~/.cache/neoc/native/<sha256>/`.
- Trust answers for archives are kept at `$XDG_CONFIG_HOME/neoc/trust/<sha256>.json`, else `~/.config/neoc/trust/<sha256>.json`.
- An XDG variable that is set but empty counts as not set.
- With neither the XDG variable nor `HOME`, neoc stops with `cannot tell where to keep neoc's files: set HOME or <variable>`.
- A library is written once per content hash and never overwritten, written beside its final name and renamed so that two runs at once never see half a file.
- Deleting the cache is safe: libraries are extracted again at the next start. Deleting a trust file is safe: the archive asks again.
- Apart from these two folders, neoc writes only what the person asked for: `neoc.json` on allow always, the files of `init`, the output of `bundle` and `compile`.

**Status today:** met 1, 2, 3, 4, 5, 6, 7. Criterion 1 named packages too until a package stopped carrying native libraries ([NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728)); the tests now use a compiled executable. Nothing in neoc removes old cache entries (inferred). The `HOME` rule is how it behaves on Linux and macOS; on Windows `HOME` is not usually set (see open question 15).

*Inferred from the code; resolves the earlier open question on the extraction cache's location.*

## Related

- Design: [neoc.json and the per-user trust store](../designs/002-neoc-json-and-trust-store.md)
- Story: [Remember answers for an archive I cannot modify](006-remember-answers-for-archives.md)
