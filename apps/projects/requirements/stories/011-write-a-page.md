---
type: story
importance: "Must have"
---

# Read and write a page

As a person documenting a project, I want to read a page and edit it in a full-window editor, so that writing has room and reading is quiet.

## Acceptance criteria

- A page opens for reading, with Edit in the bar.
- Edit opens an editor with Cancel, Save and the title and text. The title is at most 120 characters, the text at most 20,000, and the text's placeholder is "Start writing".
- Save is unavailable until something changed, the title is not blank and both limits are met, and the footer says why.
- A page just added from the Pages tab opens straight in the editor.
- A refused save keeps what I typed and says why.
- The page's text sits on the white ground. It wraps wherever it must, a long word or address included; a code block keeps its lines and scrolls sideways inside its own box; the page never scrolls or scales sideways. The page's title wraps in full above it.
- The editor wraps every line of the title and the text, so nothing in it scrolls sideways.

## Related

- Design: [Projects window](../designs/002-projects-window.md)
- Decision: [Pages are a tree, and a new page opens for writing](../decisions/005-pages-are-a-tree-and-a-new-page-opens-for-writing.md)
- Decision: [Limits apply the same to everyone](../decisions/010-limits-apply-the-same-to-everyone.md)
- Decision: [Long content stays inside its box](../decisions/011-long-content-stays-inside-its-box.md)
- Decision: [Long-form text sits on white, the cards beside it](../decisions/012-long-form-text-sits-on-white.md)
