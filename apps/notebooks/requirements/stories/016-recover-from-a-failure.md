---
type: story
importance: "Must have"
---

# Recover from a failure or an outside change

As a person using VOS, I want a failure or someone else's change to never cost me my writing, so that I can trust the app.

## Acceptance criteria

- When a save fails, the text stays in the text area, the footer shows `Couldn’t save` in red, and a banner says VOS did not answer.
- While a save is failing, a conflict is waiting for a choice, or text is being rescued from a deleted note, the person cannot leave the note, switch notebook, choose a Library entry or rename it, so typing is not lost; typing again clears a save message and tries again.
- If the open note is deleted somewhere else, it closes and a message names it (by its stored title); any unsaved text is kept, and the person chooses Save as New Note (under a free title) or Discard.
- If an agent writes the open note: Read shows the new text at once; Write reloads when nothing is unsaved; otherwise the person's text is kept, a notice says the note changed somewhere else, autosave pauses, and the person chooses Keep Mine (their text replaces the agent's) or Use Theirs (their unsaved edits are dropped).
- If the first load fails, the window says so with Try Again.
- A failed tick or rename changes nothing and says why.
- A message belongs to the note it was about: it goes when the person opens another note, and a limit or save message goes when the text is fixed.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Save automatically and never lose typing](../decisions/004-save-automatically.md)
- Decision: [Agents read and write notes, but do not restructure them](../decisions/005-agents-read-and-write-but-do-not-restructure.md)
