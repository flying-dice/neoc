---
type: story
importance: "Must have"
---

# Remember allowed modules in neoc.json

As a product engineer, I want the modules a project needs written down in a file, so that the next run, a teammate and CI need no prompt and no flags.

## Acceptance criteria

- `neoc.json` with `{ "allow": ["@neoc/http"] }` allows `@neoc/http` with no prompt and no flag.
- neoc looks for `neoc.json` in the current directory and then in each directory above it, and uses the nearest.
- Allow always updates the file it found, or creates `neoc.json` in the current directory when there is none.
- Rewriting keeps the file's other keys exactly as written and in place, and keeps `allow` sorted, one module per line.
- A `neoc.json` that is not valid JSON, or whose `allow` is not an array of strings, stops the run with an error that names the file.
- A namespaced module name in the file that does not exist is an error that names the file and lists the closest names.
- A native library is allowed by its bare name (`"allow": ["my_lib"]`).

**Status today:** met 1, 2, 3, 4, 5, 6, 7 (a bare name is not checked until it is required, and the README says so). The search starts from the working directory, not the script's directory; a package run ignores it and reads the package's own file ([Run an app from a folder, a zip or a tar.gz](007-run-an-app-from-a-folder-or-archive.md)).

## Notes

Whether a file in a parent directory should be able to grant anything is open question 3.

## Related

- Design: [neoc.json and the per-user trust store](../designs/002-neoc-json-and-trust-store.md)
