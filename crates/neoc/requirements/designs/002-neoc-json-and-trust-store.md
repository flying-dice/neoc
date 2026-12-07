---
type: design
---
# neoc.json and the per-user trust store

## API proposal

### Domain model

| Type | Visibility | What it is |
|---|---|---|
| `neoc.json` | Public | A JSON object. `allow` is an array of module names. |
| Trust file | Public | The same format, at `$XDG_CONFIG_HOME/neoc/trust/<sha256>.json` (else `~/.config/neoc/trust/`), one per archive content. |
| `main`, `entry` | Public | Keys naming a package's entry module (`main` first, then `entry`); read from a package's `neoc.json` only. |
| Other keys | Public | Kept untouched, in place, when neoc rewrites the file. |
| Native cache | Private | At `$XDG_CACHE_HOME/neoc/native/<sha256>/` (or `~/.cache/neoc/native/<sha256>/`), each writer stages a unique file and publishes it only if the target is absent. Containers sharing a cache may reuse a process ID. [Cache requirements](../stories/027-know-where-neoc-keeps-its-files.md) |

### Example

```json
{ "allow": ["@neoc/http", "my_lib", "@neoc/fs"] }
```

### Rules

| Case | Behaviour |
|---|---|
| Lookup for a script, `-e`, `bundle`, `compile` | The current directory (for `compile`, the app's folder), then each directory above it; the nearest file wins. |
| Lookup for `neoc run <dir\|archive>` | The package's own `neoc.json` only; the working directory's is ignored. |
| Allow always, file found | Update that file, keep other keys in order, write `allow` sorted one module per line. |
| Allow always, no file | Create `neoc.json` in the current directory. |
| Directory package | Its own `neoc.json`, created if absent. Its `allow` is a request confirmed once, the answer kept in the trust store under the hash of the directory's path. A module allowed always at a per-module prompt is written to the directory's own `neoc.json` and recorded as accepted in the trust store too, so the request it has become does not ask about it again. |
| Archive | The trust file keyed by the archive's SHA-256, added to the archive's own `neoc.json`. A changed archive has a new key. |
| Invalid JSON, not an object, or `allow` not an array of strings | The run stops with an error naming the file and showing the expected shape. |
| Unknown built-in module name (`@neoc/jsn`, `@lute/proces`) | An error naming the file or flag and listing the closest names. |
| Bare name (a native library) | Never checked when read; it is looked for only when required. |
| `HOME` and the XDG variable both missing | An archive run stops: `cannot tell where to keep neoc's files`. A folder or an executable that needs neither the trust store nor the cache runs. |

### Proposal

A native name is allowed by name only, never by file hash ([decision](../decisions/021-native-grants-record-the-name-only.md)). The file never holds a search path or an environment value ([Follow Lua 5.1 module loading exactly](../decisions/006-follow-lua-51-module-loading-exactly.md)).

## Notes

See the index open questions on upward lookup (3) and on a directory's trust key (4). A package's own `allow` is a request the person confirms, not a grant ([decision](../decisions/019-a-packages-allow-list-is-a-request.md)): one prompt lists every requested module (no / once / always), and without a terminal the package is refused with the list and `--allow`.

## Related

- Story: [Remember allowed modules in neoc.json](../stories/005-remember-allowed-modules-in-config.md)
- Story: [Remember answers for an archive I cannot modify](../stories/006-remember-answers-for-archives.md)
- Story: [Run an app from a folder, a zip or a tar.gz](../stories/007-run-an-app-from-a-folder-or-archive.md)
- Story: [Know where neoc keeps what is mine](../stories/027-know-where-neoc-keeps-its-files.md)
- Decision: [Write allow always where the code lives](../decisions/004-write-allow-always-where-the-code-lives.md)
- Decision: [Follow Lua 5.1 module loading exactly](../decisions/006-follow-lua-51-module-loading-exactly.md)
