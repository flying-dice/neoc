---
type: decision
decided_on: 2026-11-30
---

# Renaming a note updates the links to it

A rename rewrites `[[Old]]`, `[[Old|text]]` and `[[Old#Heading]]` in the notebook's notes, the renamed note's own included, keeping the text and heading, and not inside code. A leading `# Old` heading in the renamed note becomes `# New`. The rename sheet says how many other notes will change.

## Rationale

A title is the link, so a rename that left links behind would break the web. Telling the person the count shows what a rename touches.

## Related

- Story: [Rename a note](../stories/010-rename-a-note.md)
- Design: [Notebooks window](../designs/002-notebooks-window.md)
