---
type: decision
decided_on: 2026-11-30
---

# Agents read and write notes, but do not restructure them

Agents have four operations: list, read, write (create, replace or append) and search. They cannot delete or rename notes, bookmark them, or create, rename or delete notebooks.

## Rationale

An agent that records what it learned is useful; one that deletes or renames could break links the person relies on. Everything an agent writes is a note the person can edit or delete. Whether agents may do more is an open question.

## Related

- Story: [List notes as an agent](../stories/017-list-notes-as-an-agent.md)
- Story: [Read a note as an agent](../stories/018-read-a-note-as-an-agent.md)
- Story: [Write a note as an agent](../stories/019-write-a-note-as-an-agent.md)
- Story: [Search notes as an agent](../stories/020-search-notes-as-an-agent.md)
- Story: [Recover from a failure or an outside change](../stories/016-recover-from-a-failure.md)
- Design: [Notebooks window](../designs/002-notebooks-window.md)
