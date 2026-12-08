---
type: story
importance: "Must have"
---

# Run an app from a folder, a zip or a tar.gz

As a product engineer or home-lab user, I want to run a project as one thing, so that I can hand an app to someone as a folder or an archive and they run it with one command.

## Acceptance criteria

- `neoc run <dir>` runs the folder's entry: `main.luau`, or the `"main"` (or `"entry"`) named in its `neoc.json`.
- `neoc run app.zip`, `app.tar.gz` and `app.tgz` run the same entry from inside the archive, whose files may sit at its root or under the one folder that holds everything.
- Inside a package, `./` in `package.path` is the package's root and `require` reads only the package's files, never the disk around it.
- A package that holds a native library (`.so`, `.dylib`, `.dll`) is refused before anything runs or is asked, naming the library and saying what to do instead: a package carries no native library (story 010 criterion 15, NEOC-728; an app's native libraries travel in its `.app.ntar`, decision 041).
- A package over 64 MiB (an archive), over 32 MiB of files, over 2,000 entries or with a path over 240 characters is refused with the limit that was hit.
- Links and hidden entries (dot-files, `node_modules`, `__MACOSX`) are skipped; an entry whose path is absolute or contains `..` makes neoc refuse the whole package, naming the entry.
- The `allow` list in a package's `neoc.json` is a request, not a grant: on the first run one prompt lists the requested modules, and the answer is stored in the trust store (for an archive keyed by its content, so a changed archive asks again). Without a terminal the request is refused like any module. The working directory's `neoc.json` plays no part.
- A package with no entry says so and suggests setting `"main"` in `neoc.json`.
- Every argument after the package's path reaches the package's script, as for a script file (`neoc run app.zip a b`; [decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md)).

**Status today:** met 1, 2, 3, 4, 5 (criterion 4 changed with NEOC-728: until then a package's library was extracted to `~/.cache/neoc/native/<sha256>/` and reached through `package.cpath`; the limits also apply to a folder, every file of it counting toward the 32 MiB whether neoc reads it or not; whether a Rust `target/` folder should count is open question 19), 6, 7, 8, 9. Criterion 7 is built: the first run asks once, listing every module the package's `allow` requests, and without a terminal the package is refused before it runs, with the list and `--allow ...` as the fix; the accepted answer is kept in the trust store (an archive's file named for its hash, a directory's for the hash of its path: open question 4; a module allowed always at a per-module prompt in a folder is recorded there too, so the next run does not ask about it as part of the request). Corrected from the README: `.tgz` and the `"entry"` key are accepted too, and an unsafe entry refuses the package where the earlier wording said it was skipped. Only `.luau` and `.lua` files of a folder are visible to `require`.

## Notes

Decided: [A package's own allow list is a request the person confirms](../decisions/019-a-packages-allow-list-is-a-request.md). A trust-store answer for the same archive is added to the package's own list.

## Related

- Design: [neoc.json and the per-user trust store](../designs/002-neoc-json-and-trust-store.md)
- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
- Decision: [A package's own allow list is a request the person confirms](../decisions/019-a-packages-allow-list-is-a-request.md)
- Decision: [Read a package into memory, under limits](../decisions/014-read-packages-into-memory-under-limits.md)
