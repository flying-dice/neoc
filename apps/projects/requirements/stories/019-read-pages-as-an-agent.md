---
type: story
importance: "Must have"
---

# Read pages as an agent

As an agent that needs context, I want to list a project's pages and read one, so that I can use what the person wrote.

## Acceptance criteria

- list_pages takes a project and returns each page's title, its parent's title (empty for a top page) and when it was updated, in tree order.
- read_page takes a project and a title (ignoring case) and returns the page.
- An unknown page fails with "There is no page called X in Website." and two pages with one title are reported, never guessed.
- Neither changes anything.

## Related

- Design: [Agent projects](../designs/001-agent-projects.md)
- Decision: [Agents raise and move issues and write pages](../decisions/003-agents-raise-and-move-issues-and-write-pages.md)
