---
type: decision
decided_on: 2026-12-01
---

# Long content stays inside its box

Whatever a project holds, the page never scrolls or scales sideways. Prose wraps wherever it must, names and titles in a row or card are cut with an ellipsis, and a code block scrolls sideways inside its own box.

## Rationale

The Skills page was first built on a phone and let one very long word or address in a skill's Markdown make its column about 1,980 points wide on a 393-point screen, so the whole page could be panned and scaled sideways. The design had no rule for content wider than the screen, so nothing in the stories, the prototype or the review would have caught it. In Projects the limits (a 60-character project name, a 200-character issue title, a 5,000-character description, a 120-character page title, 20,000 characters of page text) are enforced the same for the person and for an agent ([decision](010-limits-apply-the-same-to-everyone.md)), and an agent can write a title or page text that is as long as they allow. The same rule is settled here before it can fail.

Each kind of content has one rule:

- **Prose** (a page's text, headings and bullets, an issue's description, the page title as it heads the page, the issue title in its own field): wraps anywhere, including inside a word or address with no break. The page title and the issue title are shown whole where they are the thing being read or edited.
- **Names and titles in a row, a card, the bar or a header**: one line cut with an ellipsis for a project name (its row and its header) and for a page row; two lines for an issue row; three lines for a Board card; the "In Parent › Child" line and a long title in a delete alert are cut in the middle, so the child's name and the ending show. The full text is one tap away, in the issue or the page.
- **A code block in a page**: keeps its lines and scrolls sideways inside its own box, with the scroll indicator showing there is more. Wrapping a code line would change what it says. Pages are a Markdown subset (headings, lists, code, bold) with no tables, so a table written in a page is ordinary text and wraps; if tables are ever added they scroll inside their box like code.
- **The editor's text**: every line wraps, so nothing in it scrolls sideways and what is typed is all visible.
- **The Board's columns on a narrow screen** already scroll sideways as a strip with the next column peeking ([story](../stories/004-see-the-board.md)); that strip is its own box, and the page does not move.
- **Pinch zoom stays available**; the rule is about the layout never being wider than the screen, not about disabling zoom.

## Related

- Stories: [Browse projects](../stories/001-browse-projects.md), [Delete a project](../stories/003-delete-a-project.md), [See a project's board](../stories/004-see-the-board.md), [List all issues](../stories/007-list-all-issues.md), [Edit an issue](../stories/008-edit-an-issue.md), [Delete an issue](../stories/009-delete-an-issue.md), [Browse a project's pages](../stories/010-browse-pages.md), [Read and write a page](../stories/011-write-a-page.md), [Add a page under a page](../stories/012-add-a-page-under-a-page.md), [Delete a page](../stories/013-delete-a-page.md)
- Decision: [Limits apply the same to everyone](010-limits-apply-the-same-to-everyone.md)
- Design: [Projects window](../designs/002-projects-window.md)
