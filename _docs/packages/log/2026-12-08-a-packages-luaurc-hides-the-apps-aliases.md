# A package's own `.luaurc` hides the app's aliases

**Observation.** neoc-rc kept a root `.luaurc` with its development aliases, including `"simd_json": "./.deps/simd_json"`. `lute pkg install` installed it with the package, as `Packages/rc@<rev>/.luaurc`. In an app whose own `.luaurc` aliased `simd_json` to `./native/simd_json`, `require("@rc/simd")` failed on neoc 0.3.0:

```
Error requiring module "@simd_json": could not resolve child component ".deps"
```

The package's file found the package's `.luaurc` before the app's, and used its alias.

**Conditions.** The package is installed by Lute 1.0.0's Loom, which installs the revision's source archive (`<source>/archive/<rev>.zip`), and the package's repository has a `.luaurc` at its root. On neoc and Lute alike, a file's alias lookup searches upwards from its folder.

**Consequence.** A package author leaves the development `.luaurc` out of the installed archive with `.gitattributes`: `/.luaurc export-ignore`. GitHub's archives honour it. Then the package's files reach the app's aliases. A package can't carry aliases of its own for its users, so it requires its dependencies by their package names and the app aliases them ([packages in neoc](../neoc.md)).

**Evidence.** [neoc-rc#1](https://github.com/flying-dice/neoc-rc/pull/1): the fix. Its CI installs each commit into a fresh project and fails if `Packages/rc@<rev>/.luaurc` exists. Run against the commit before the fix (ab08101), the check fails with "the installed package carries rc's development .luaurc".
