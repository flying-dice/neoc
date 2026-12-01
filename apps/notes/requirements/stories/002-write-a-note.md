---
type: story
importance: "Must have"
---

# Write a note

As a person using VOS, I want to start a note and just type, so that I never have to think about saving.

## Acceptance criteria

- The compose button starts a blank note in the folder being shown (the first folder when All Notes is shown) and opens it ready to type.
- The compose button is not offered in Recently Deleted.
- A note is plain text of at most 20,000 characters; typing beyond that is not accepted.
- What is typed is saved about 0.6 seconds after typing stops, when the person leaves the note and when the window loses focus; there is no Save button.
- A new blank note has the cursor in it, ready to type.
- Near the limit the note says how many of the 20,000 characters are used (from 19,000), and at the limit says that text beyond it is not kept.
- An "Edited" line above the text shows the date and time of the last change to the text; saving identical text, pinning and moving do not change it.
- A note that is blank when the person leaves it is removed for good, and never appears in Recently Deleted.
- Long unbroken text in a note (a word, a link or a token), the first line included, wraps within the screen so the whole of it can be read; at any width down to 360 the page never scrolls or scales sideways, and pinch zoom still works. Notes is plain text, so nothing in a note scrolls sideways.

## Related

- Design: [Notes window](../designs/002-notes-window.md)
- Decision: [Plain text only](../decisions/001-plain-text-only.md)
- Decision: [Save as you type](../decisions/002-save-as-you-type.md)
- Decision: [A blank note is not kept](../decisions/008-a-blank-note-is-not-kept.md)
- Decision: [Long content stays inside its box](../decisions/010-long-content-stays-inside-its-box.md)
