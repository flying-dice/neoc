---
type: requirements-index
status: "DRAFT"
---

# Projects product requirements

Projects is a single-person workspace for lightweight projects: an issue board and pages of writing beside each project, which agents can raise issues in, move them and write pages in, in the same workspace the person sees.

## Objective

Let a person keep track of what is being done and what has been written for each of their projects in one place, and let agents contribute to it visibly without taking it over.

## Context

A project has a name, a short key and an assigned colour. It holds issues (each with a key like WEB-12, a title, a description, a type, a priority and a status) and pages (text with a title, in a tree). The person uses the Projects window. Agents use six operations: they list issues, add an issue, move an issue, list pages, read a page and write a page.

Grounded in the owner's brief (an issue board plus pages beside each project; agents can raise and move issues and write pages) and a read of the current app, done at the owner's request and recorded in a brief. The vault describes the intended product. Where a story differs from today's behaviour it is called out in a decision or an open question. Nothing here was taken from user research: none was done.

## Stories

- [Browse projects](stories/001-browse-projects.md)
- [Create a project](stories/002-create-a-project.md)
- [Delete a project](stories/003-delete-a-project.md)
- [See a project's board](stories/004-see-the-board.md)
- [Add an issue](stories/005-add-an-issue.md)
- [Move an issue between columns](stories/006-move-an-issue.md)
- [List all issues](stories/007-list-all-issues.md)
- [Edit an issue](stories/008-edit-an-issue.md)
- [Delete an issue](stories/009-delete-an-issue.md)
- [Browse a project's pages](stories/010-browse-pages.md)
- [Read and write a page](stories/011-write-a-page.md)
- [Add a page under a page](stories/012-add-a-page-under-a-page.md)
- [Delete a page](stories/013-delete-a-page.md)
- [Keep or discard unsaved changes](stories/014-keep-or-discard-changes.md)
- [Recover from a failure](stories/015-recover-from-a-failure.md)
- [List issues as an agent](stories/016-list-issues-as-an-agent.md)
- [Raise an issue as an agent](stories/017-raise-an-issue-as-an-agent.md)
- [Move an issue as an agent](stories/018-move-an-issue-as-an-agent.md)
- [Read pages as an agent](stories/019-read-pages-as-an-agent.md)
- [Write a page as an agent](stories/020-write-a-page-as-an-agent.md)
- [See agents' changes arrive](stories/021-keep-in-step-with-agents.md)

## Designs

- [Agent projects](designs/001-agent-projects.md) (API proposal)
- [Projects window](designs/002-projects-window.md) (UI; Swift prototype in [prototype/Projects.swift](prototype/Projects.swift))

## Decisions

- [Colour is assigned, not chosen](decisions/001-colour-is-assigned-not-chosen.md)
- [Issue keys are permanent and never reused](decisions/002-issue-keys-are-permanent-and-never-reused.md)
- [Agents raise and move issues and write pages](decisions/003-agents-raise-and-move-issues-and-write-pages.md)
- [Board, Issues and Pages are views of one project](decisions/004-board-issues-and-pages-are-views-of-one-project.md)
- [Pages are a tree, and a new page opens for writing](decisions/005-pages-are-a-tree-and-a-new-page-opens-for-writing.md)
- [Projects and project: two columns that collapse to a stack](decisions/006-two-columns-that-collapse-to-a-stack.md)
- [Every move has a way that is not dragging](decisions/007-every-move-has-a-way-that-is-not-dragging.md)
- [An agent never overwrites what is being edited](decisions/008-an-agent-never-overwrites-what-is-being-edited.md)
- [Deleting says what goes with it](decisions/009-deleting-says-what-goes-with-it.md)
- [Limits apply the same to everyone](decisions/010-limits-apply-the-same-to-everyone.md)
- [Long content stays inside its box](decisions/011-long-content-stays-inside-its-box.md)
- [Long-form text sits on white, the cards beside it](decisions/012-long-form-text-sits-on-white.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. Screen reader users hear each project's name, key and open count, each card's key, title, priority, type and status, field errors, and the result of a move, a save and a delete. Priority and status are never shown by colour alone. Moving a card never requires dragging ([decision](decisions/007-every-move-has-a-way-that-is-not-dragging.md)).
- **Responsive layout.** Two columns from 900 points wide, the project list behind a button from 700, a stack of full-width screens below that, down to 360 by 420. Every function stays available at every width.
- **No sideways overflow.** At every supported width, down to 360 by 420, the page never scrolls or scales sideways, whatever a project holds, and pinch zoom stays available. Long unbroken text (a long word, path or address) wraps within its box wherever it must; a name or title in a row, card, header or alert is cut with an ellipsis (one line for a project name and a page row, two for an issue row, three for a Board card, and the middle of a long title in a delete alert); a code block in a page scrolls sideways inside its own box and does not move the page; the editor wraps every line. See [Long content stays inside its box](decisions/011-long-content-stays-inside-its-box.md).
- **Reliability.** A refused or failed save never loses what was typed. Projects, issues and pages persist across closing and reopening the window. A write by an agent never replaces text the person is typing.
- **Limits.** Project name at most 60 characters; key two to five letters or digits with a letter first; issue title at most 200; issue description at most 5,000; page title at most 120; page text at most 20,000. Each limit holds the same for the person and for an agent ([decision](decisions/010-limits-apply-the-same-to-everyone.md)).
- **Content.** Pages and descriptions are text. Whether pages are rendered as Markdown is an open question. Long-form text (a page, an issue's description) sits on the primary ground with its cards in the secondary grey ([decision](decisions/012-long-form-text-sits-on-white.md)).
- **Consistency of order.** Cards run from high priority to low and then by creation; issues in a list by creation; pages as a tree by creation. The same order is what an agent receives.

## Out of Scope

- Search, assignees, due dates, labels, comments, and manual ordering within a column.
- Renaming a project, changing its key or colour, and moving an issue between projects.
- Agents creating or deleting projects, editing an issue beyond its status, or deleting anything.
- Import and export, sharing, and history of edits.

## Open questions

- Should agents be able to create a project, edit an issue beyond its status, set a status when raising one, or delete things? See [Agent projects](designs/001-agent-projects.md).
- Should `write_page` replacing an existing page be allowed without a warning, given it reports `created: false` but cannot be undone by the agent? See [Agent projects](designs/001-agent-projects.md).
- Should project names and page titles within a project be unique, so the "More than one ..." failures cannot arise?
- Should a project be renameable, its key changeable, and its colour chosen? See [Known limits](designs/002-projects-window.md#known-limits-and-decisions-needed).
- Should issues move between projects?
- Should issues have an assignee, due date, labels or comments, and should the board be searchable?
- Should a column support manual ordering, or is priority then creation enough? See [Known limits](designs/002-projects-window.md#known-limits-and-decisions-needed).
- Should Done issues leave the board after a while, or stay for ever?
- Should deletes cascade after one confirmation, or should there be a trash or undo? See [Known limits](designs/002-projects-window.md#known-limits-and-decisions-needed).
- Are pages Markdown, rendered when read, or plain text? The prototype renders a small Markdown subset as an assumption. See [Known limits](designs/002-projects-window.md#known-limits-and-decisions-needed).
- Should Cancel on a page just named from the list keep the empty page (the design's choice) or remove it? See [decision](decisions/005-pages-are-a-tree-and-a-new-page-opens-for-writing.md).
- Should the window warn when a card was moved by an agent while the person was dragging it, or is last write wins enough? See [Known limits](designs/002-projects-window.md#known-limits-and-decisions-needed).
- Should the New Project form's Key hint say a key is permanent? Today no product rule says whether a key can later change.
- Should an issue or page made or changed by an agent be marked as such? The objective asks for agents to contribute visibly. See [Known limits](designs/002-projects-window.md#known-limits-and-decisions-needed).
- How long should Undo last, should it have a keyboard shortcut, and should it be a stack? See [Known limits](designs/002-projects-window.md#known-limits-and-decisions-needed).
- Does choosing a status in the issue's picker count as a move for Undo and announcements? The design says yes.
- When a name and a key both match in a lookup, which wins? The design says an exact key wins; two equal names are reported, never guessed.
- What does `write_page` do when `under` matches two pages? The design reports it. See [Agent projects](designs/001-agent-projects.md).
- Should the key suggestion avoid a key already in use? The design proposes the next free one (WEB2).
- Is "white glyph where it reaches 3:1, else black" the right rule for project tile glyphs? See [Known limits](designs/002-projects-window.md#known-limits-and-decisions-needed).
- Should dragging also work with a keyboard (a pick-up and drop-on-column gesture), beyond the menu and VoiceOver actions? See [Known limits](designs/002-projects-window.md#known-limits-and-decisions-needed).
