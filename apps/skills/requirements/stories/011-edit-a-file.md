---
type: story
importance: "Must have"
---

# Edit a file in the editor

As a person writing a skill, I want a dedicated editor for each file, with a preview for Markdown, so that I can write comfortably and see how it will read.

## Acceptance criteria

- Edit opens a full-window editor titled with the file's path, with Cancel and Save, a footer showing line and character counts, and a monospace text area.
- For a Markdown file the editor has Write and Preview; Preview shows the same rendering as the reading view, without the front matter.
- Save is unavailable until the text differs from what was saved, and for SKILL.md until it is not blank.
- Save writes that file at once and returns to the reading view showing the new text.
- Editing one file never changes another.
- A line longer than the screen wraps in the editor and in its Preview; neither scrolls sideways, and a wide code block or table in Preview scrolls inside its own box.

## Related

- Design: [Skills window](../designs/002-skills-window.md)
- Decision: [Save each file on its own](../decisions/006-save-each-file-on-its-own.md)
- Decision: [Separate reading from editing](../decisions/004-separate-reading-from-editing.md)
