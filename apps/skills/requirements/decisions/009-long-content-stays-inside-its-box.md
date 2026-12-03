---
type: decision
decided_on: 2026-12-01
---

# Long content stays inside its box

Whatever a skill contains, the page never scrolls or scales sideways. Prose wraps wherever it must, names and chips are cut with an ellipsis, and code blocks and tables scroll sideways inside their own box.

## Rationale

The first working build of the Skills page on a phone let one very long word or URL in a skill's Markdown make the detail column about 1,980 points wide on a 393-point screen, and the whole page could be panned and scaled sideways. The design had no rule for content wider than the screen, so nothing in the stories, the prototype or the review would have caught it. Reading a skill is the product, and a skill's text is written by people and agents, so it will contain long lines.

Choices, each one the rule for its kind of content:

- **Prose** (paragraphs, headings, list items, Properties values, the source view): wraps anywhere, including inside a word or URL with no break.
- **Names and tags in a row, a title or a chip**: one line, cut with an ellipsis; a file name is cut in the middle so its ending (`.md`) stays. The full text is in Properties or the file.
- **Code blocks and tables** as rendered in Preview (reading view and the editor's Preview): they keep their lines and scroll sideways inside their own box, with the scroll indicator showing there is more. Wrapping a code line or a table row would change what it says.
- **Plain text** (the Source tab and the editor's Write): every line wraps and keeps its line number beside its first row, a code block's lines included, because here the file is shown as text, not as a code block. Nothing in them scrolls sideways.
- **Pinch zoom stays available**; the rule is about the layout never being wider than the screen, not about disabling zoom.

## Related

- Stories: [Browse skills](../stories/001-browse-skills.md), [Read a skill and its files](../stories/002-read-a-skill.md), [Find a skill](../stories/003-find-a-skill.md), [Add a skill or a file](../stories/004-add-a-skill.md), [Edit a file in the editor](../stories/011-edit-a-file.md)
- Design: [Skills window](../designs/002-skills-window.md)
