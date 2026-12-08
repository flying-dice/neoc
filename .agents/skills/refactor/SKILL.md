---
name: refactor
description: Clear one clean-code TODO marker (from the fd-build review) per pass. Picks the highest-scored marker, fixes it, verifies, reports, stops. Run repeatedly to work the list down.
---

# refactor

One pass, one fix. The markers come from the clean-code review in the [fd-build](../fd-build/references/review.md) skill.

1. Scan for `// TODO: clean-code -` markers.
2. Pick the highest-scored one.
3. Fix it and remove the marker.
4. Run the checks of the crate or package it touches (for the Rust workspace, `scripts/lute.sh run scripts/check-neoc.luau`).
5. Report what changed, where, and the score cleared.
6. Stop.

If there are no markers, or every marker scores 0.5 or below, report "clean"
and stop.
