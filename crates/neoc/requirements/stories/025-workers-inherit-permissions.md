---
type: story
importance: "Must have"
---

# Workers never get more than the script that started them

As a product engineer, I want a worker my script starts with `@neoc/thread` to be held to the same permissions as the script, so that splitting work across threads cannot be a way round the modules I allowed.

## Acceptance criteria

- A worker can load exactly the modules the run allowed (flags, `neoc.json`, the trust store, answers so far) and no others.
- A module a worker requires that is not allowed is asked about or refused as for the script, with the call site.
- An answer given for a worker (allow once, allow always, no) holds for the script and every other worker for the rest of the run.
- A worker finds Luau files and native libraries as its parent does, and is subject to the same unsafe-globals removal.
- A worker of an embedder is built with the embedder's own choices ([Embed the runtime](019-embed-the-runtime.md)).

**Status today:** met 1, 2, 3, 4, 5 by construction (a worker's engine is built from the same configuration and the same policy object); only file resolution has a test of its own.

*Inferred from the code. The earlier vault named this nowhere.*

## Related

- Story: [Run a script with only the modules it was allowed](001-run-with-only-allowed-modules.md)
- Decision: [A worker is never offered more than its parent](../decisions/016-workers-never-get-more-than-their-parent.md)
