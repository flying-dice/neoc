---
type: design
---
# Permission prompt and refusal

## API proposal

A consumer-facing description of what a person sees and types. The prompt and the refusal below are what neoc prints today (read from the code and its tests); the compiled-executable refusal is shown as printed, which differs from the earlier proposal.

### Domain model

| Type | Visibility | What it is |
|---|---|---|
| Module name | Public | `@neoc/fs`, `@neoc/http`, or a bare native name such as `my_lib`. For a library found by the all-in-one loader, the whole required name (`a.b`). |
| Call site | Public | File, line and source line of the `require` (or `<eval>:1`). |
| Answer | Public | `n`, `no` or Enter (no); `o`, `once` (allow once); `a`, `always` (allow always). Case-insensitive; anything else asks again; end of input is no. |
| Grant source | Private | Which of flag, `neoc.json`, trust file or answer allowed a module. Not shown to scripts. |

### Prompt (stdin and stderr are terminals, no `--no-prompt`)

```
⚠ neoc wants to load @neoc/http
  at scripts/fetch.lua:12   local http = require("@neoc/http")
Allow? [n]o / allow [o]nce / allow [a]lways (writes neoc.json) ›
```

For a native library the first line reads `neoc wants to load native module my_lib (my_lib.dylib)`. The path in the last line is relative to the working directory when the file is inside it (`pkg/neoc.json` for a folder package), otherwise absolute (the trust file for an archive). The prompt goes to stderr, so a script's standard output stays clean.

A package's `allow` list is asked about once, before it runs, with the same three answers; the last line names the trust file the answer is kept in:

```
⚠ app.zip asks to load these modules:
    @neoc/json
    @neoc/time
Allow? [n]o / allow [o]nce / allow [a]lways (writes /home/me/.config/neoc/trust/<sha256>.json) ›
```

Without a terminal the package is refused before it runs: `app.zip asks to load @neoc/json, @neoc/time, and there is nobody to ask. Run it with --allow @neoc/json,@neoc/time, or run it once at a terminal and accept`.

### Refusal (no terminal, or `--no-prompt`)

```
  × require: permission denied for module "@neoc/http"
   ╭─[scripts/fetch.lua:12:14]
12 │ local http = require("@neoc/http")
   ·              ─────────┬─────────
   ·                       ╰── loaded here
  help: not allowed. Add "@neoc/http" to "allow" in neoc.json, run with --allow @neoc/http, or run with -A
```

The framed snippet is cut from the file the refused `require` is in: the entry script, or another Luau file of the script, the package or the bundle, named by the chunk the call site reports.

### Flags

| Flag | Effect |
|---|---|
| `--allow <module>` | Allow for this run. Repeatable or comma-separated; adds to `neoc.json`. |
| `-A`, `--allow-all` | Allow every module. Wins over `--no-prompt`. |
| `--no-prompt` | Never ask. |

### Refusal inside a compiled executable

```
  × require: permission denied for module "@neoc/http" at <chunk>:12 — this executable was built without it. Rebuild it with "@neoc/http" allowed (neoc.json, --allow @neoc/http or -A)
```

One diagnostic line with the call site (what `<chunk>` reads is not verified), no code and no source frame (an executable built before permissions existed, or under `-A`, has no list and never refuses: open questions 1 and 2).

## Notes

- A module is asked about once per run; a refusal also holds for the run. Workers and scripts of one command share the answers.
- The help line is the same three fixes everywhere, except in a compiled executable, where only a rebuild helps.
- The message is catchable with `pcall` and carries the same text.
- When allow always cannot write its file, neoc prints `warning: <file>: cannot write it ...; <module> is allowed for this run only`.
- Errors carry a code: `neoc::E0004` for a refusal.

## Related

- Story: [Decide at a permission prompt](../stories/002-decide-at-a-permission-prompt.md)
- Story: [Grant modules with flags](../stories/003-grant-modules-with-flags.md)
- Story: [Be refused clearly when there is nobody to ask](../stories/004-refuse-clearly-without-a-terminal.md)
- Story: [Run a compiled executable under zero trust](../stories/016-run-a-compiled-executable-safely.md)
- Story: [Understand a failure from its message](../stories/017-understand-a-failure.md)
- Decision: [Deny modules by default, per module](../decisions/002-deny-modules-by-default.md)
- Decision: [Ask at the first require, showing the call site](../decisions/003-ask-per-module-at-first-require.md)
