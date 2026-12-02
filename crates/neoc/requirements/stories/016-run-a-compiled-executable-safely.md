---
type: story
importance: "Must have"
---

# Run a compiled executable under zero trust

As a home-lab user or CI author, I want a compiled executable to carry exactly the permissions it was built with and never ask, so that a binary I copy around behaves the same everywhere and cannot be talked into more.

## Acceptance criteria

- The executable carries the modules in `neoc.json`, the `--allow` flags and the allow always answers present at build time.
- The executable never carries an allow once answer.
- The executable never prompts, even at a terminal.
- A module outside the carried set is refused with an error that says the executable was built without it, and that the fix is to rebuild with the module allowed.
- The refusal shows the call site.
- An executable cannot be given more modules at run time by flags or a `neoc.json` beside it: its arguments are the script's, and neoc's own command line is not parsed.

**Status today:** met 2, 3, 4, 6; partly met 1 (`neoc compile` carries only `neoc.json`, as it has no flags and never prompts; a `lib:compile` build carries all three; and a build under `-A` or an executable without a list loads any module, a deliberate escape hatch), 5 (the message names the module and `<file>:<line>`, but as plain text, without the framed source snippet).

## Notes

Executables built before zero trust, and ones built under `-A`, are allow-all by decision ([Allow-all executables are a deliberate escape hatch](../decisions/020-allow-all-executables-are-a-deliberate-escape-hatch.md)). Two edges stay open: allow once at build time (open question 1) and `lib:compile` against `neoc compile` (4). A build by `lib:compile` also carries whatever the building script itself was granted, `lib:compile` included (open question 7).

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
- Decision: [Allow-all executables are a deliberate escape hatch](../decisions/020-allow-all-executables-are-a-deliberate-escape-hatch.md)
- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
