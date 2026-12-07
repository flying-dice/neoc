# External issues

An internal log of defects and limits found in projects neoc depends on or follows. We keep it here rather than filing upstream (the user, 2026-12-07).

One folder per project (`lute/`, `luau/`, `mlua/`, and a new folder for any other), one file per issue, named for what goes wrong. Each file says:

- **What:** what the project does, and the version it was seen in.
- **See it:** how to reproduce it, or the evidence.
- **neoc:** what neoc does instead. When a decision record settles neoc's response, link it; otherwise link the story or design that records the choice.
- **Found:** when and where.

Add an issue when something external turns out to be a bug, or a missing capability that cost us a workaround. A difference from Lute that neoc matches on purpose is not an issue; it belongs in story 030's known differences (`crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md`).
