---
type: decision
decided_on: 2026-12-01
---

# Long-form text sits on white, the cards beside it

A page and an issue's description are read and written for a long time, so they sit on the primary (white) ground. The issue and page panes are on that ground; the cards in them (an issue's Title and Details, a page's Pages Under It) are inset cards filled with the secondary grey. The Board, the Issues and Pages lists and the Projects list stay on the grouped grey, because they are panes made of cards and rows.

## Rationale

The first design put every pane on the grouped grey, so a page's text looked like another settings pane and an issue's description sat in a white box on grey. Apple's own reading and writing surfaces (Notes, Mail) put long text on white, and the grouped grey belongs to panes of cards. The Notes app in this repo, the Notebooks note and the Skills body were settled the same way ([Skills decision 010](../../../skills/requirements/decisions/010-reading-text-sits-on-white.md)).

In an issue the Title and Details are fields in cards, and the Description is text: it has no card, so its text sits directly on the white ground in the same 16 point margin as the cards, under its header. In a page the text and its headings come first and Pages Under It ends the page as a card, as the story says. The editor was already on the primary ground and keeps its banners on the secondary fill.

## Related

- Stories: [Edit an issue](../stories/008-edit-an-issue.md), [Read and write a page](../stories/011-write-a-page.md), [Add a page under a page](../stories/012-add-a-page-under-a-page.md)
- Decision: [Long content stays inside its box](011-long-content-stays-inside-its-box.md)
- Design: [Projects window](../designs/002-projects-window.md)
