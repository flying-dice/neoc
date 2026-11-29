# Projects: requirements

## Summary

Projects keeps work one project at a time, for a person and their agents. Each project has issues that move across a
three-column board, and pages of writing beside them. It runs as an app in a vos window. Its backend keeps everything
in the app's own database and offers the projects to agents as tools. When an agent changes something, the open
window shows it straight away, with no reload.

**Elevator pitch:** a small, calm project tracker for one person and the AI agents working with them. Name a project,
put its work on a board, write down what you know beside it, and let your agents raise, move and write things in the
same place you're looking at.

## Requirements

User stories, prioritised with MoSCoW: **M**ust, **S**hould, **C**ould, **W**on't (this time).

| # | As a… | I want to… | So that… | MoSCoW |
| --- | --- | --- | --- | --- |
| **Projects** | | | | |
| R1 | person | start a project with a name and a short key (WEB) that its issues are numbered under (WEB-1, WEB-2) | each piece of work has a name I can say and find | M |
| R2 | person | have the key suggested from the name, and be told at the form when it isn't valid (2–5 letters or digits, a letter first) or another project has it | I can't make a project the app will refuse | M |
| R3 | person | see all my projects, each with how many of its issues are still open | I know where work is waiting | M |
| R4 | person | delete a project with its issues and pages, after being asked | I can clear away finished work without losing anything by accident | M |
| **Board and issues** | | | | |
| R5 | person | see a project's issues on a board in three columns (To Do, In Progress, Done), the most pressing first | I can see the state of the work at a glance | M |
| R6 | person | add an issue with a title, a kind of work (Task, Bug, Story), a priority (Low, Medium, High) and the column it starts in | it lands in the right place the first time | M |
| R7 | person | move an issue to the next column from the board, or to any column from the issue itself | I can keep the board true as work moves | M |
| R8 | person | open an issue and change its title, kind, priority, column and description, and see when it last changed | the issue says what is actually known | M |
| R9 | person | delete an issue, after being asked | mistakes and duplicates go away | M |
| R10 | person | see every issue of a project in one list, with its key, kind, priority and column | I can scan everything, not just one column | M |
| R11 | person | start a new issue from a column, already in that column | adding where I'm looking is one step | S |
| R12 | person | drag a card to another column, or swipe an issue in the list to move or delete it | moving work is quick with a pointer or a finger | C |
| **Pages** | | | | |
| R13 | person | add a page to a project, read it and rewrite its title and text | what I know about the work lives beside it | M |
| R14 | person | add pages under a page and see where a page sits (In Design › Colours) | writing can be organised as it grows | M |
| R15 | person | delete a page with the pages under it, after being asked | old writing can be cleared | M |
| **Agents** | | | | |
| R16 | person working with agents | have my agents list, add and move issues, and list, read and write pages, through the app's tools | they can do the project work I give them | M |
| R17 | person | see what an agent changed in the open window, as it happens | I never act on a stale board or page | M |
| **Everywhere** | | | | |
| R18 | person | be asked before anything typed is thrown away (Cancel or Escape in a sheet with something in it) | I don't lose writing by mistake | M |
| R19 | person | close the window and find everything as I left it | the app is somewhere I can keep work | M |
| R20 | person | use the app in a narrow window, one screen at a time, with Back | it works beside other windows | M |
| R21 | person using a keyboard | add with Return, cancel with Escape, start typing in a sheet at once, and reach every action | I don't need a pointer | S |
| R22 | person | have the app follow light or dark as vos does | it sits comfortably with the rest of my screen | S |
| R23 | person | tell projects apart by colour in the list | I find the one I want faster | S |
| R24 | person | assign an issue to a person or an agent | I can see who is doing what | W |
| R25 | person | search across issues and pages | I can find things in a large project | W |

## User interaction and design

The design is a plain Framework7 app (`index.html`, `app.js`). [README.md](README.md) explains how it was arrived at.
A window 700 or more wide shows the projects beside the project that is open (Framework7's master-detail). A narrower
window shows one screen at a time, with Back and swipe back. Pictures are at the app's default window size (1040×680)
and at 420 wide.

**The board (R3, R5, R7, R11).** The projects on the left, with their open counts. The project's bar has **+** (new
issue) and **⋯** (Delete Project); Board, Issues and Pages are the tab bar at the foot. Cards open the issue; the button at a card's
foot moves it a column on; each column ends with **New Issue**.

![The board](screenshots/01-board.png)

![The board, dark](screenshots/02-board-dark.png)

**The issues (R10, R12).** Every issue of the project with its kind, key, priority and column. Swipe right to move it
on, swipe left to delete (which asks).

![The issues](screenshots/03-issues.png)

**An issue (R7, R8, R9).** Pushed onto the board, with Back to where it was opened from. Its title is typed over in
place. Status, Type and Priority open as choices in a popover. **⋯** holds Delete Issue.

![An issue, choosing its column](screenshots/04-issue.png)

**Adding (R1, R2, R6).** **+** opens a form sheet. The New Issue sheet takes a title, then the kind, priority and
column as segmented choices. The New Project sheet suggests a key from the name, and says why a key can't be used.

![New Issue](screenshots/05-new-issue.png)

![New Project, with a key that is taken](screenshots/06-new-project-taken.png)

**Pages (R13, R14, R15).** Each page followed by the pages under it, saying where it is. A page shows where it sits,
its title, when it changed and its text, then the pages under it with **New Page Under It**. **Edit** opens the title
and text in a sheet. **⋯** holds Delete Page, which on a wide window asks in a popover over the button.

![The pages](screenshots/07-pages.png)

![A page](screenshots/08-page.png)

![Deleting a page asks first](screenshots/09-delete-page.png)

![Editing a page, dark](screenshots/10-edit-page-dark.png)

**A narrow window (R20).** The projects alone, then a project pushed over them with Back. The board's columns sit one
under another.

![The projects in a narrow window](screenshots/11-narrow-projects-dark.png) ![The board in a narrow window](screenshots/12-narrow-board.png)

## Decisions

| # | Question | Decision | Status |
| --- | --- | --- | --- |
| D1 | What draws the app's UI? | Framework7 (9.4, Svelte components in the app, its plain build in the design), iOS theme, as it comes. The vos kit is not used. | Resolved (2026-11-29) |
| D2 | Does any vos styling reach the app? | No. The app's page leaves the kit's sheet and elements out (`vos({ kit: false })`), and its Storybook loads no vos sheet. The shell only frames the window. | Resolved |
| D3 | How do you get around? | Framework7's router with a master-detail view at 700 wide: the projects are the master; a project, an issue and a page are detail routes; issues and pages are pushed onto their project. | Resolved (design iteration 1) |
| D4 | Cards or rows on the board? | Cards. Three columns beside the list are about 208px wide, and list rows cut every title off; a card's text wraps. Rows stay in the Issues list. | Resolved (iteration 2) |
| D5 | How is something added? | **+** in the bar opens a form sheet. The New Issue/New Page rows at the end of columns and lists are shortcuts to the same sheet. No always-visible field. | Resolved |
| D6 | Where does deleting live? | In **⋯**, not as a bar button, and it always asks: an action sheet, a popover over the button on a wide window. A swipe that deletes asks too. | Resolved |
| D7 | Board, Issues and Pages: a segmented control or a tab bar? | Framework7's tab bar with icons, at the foot of the project's screen, as the kitchen sink has it. A segmented control under the bar was tried and dropped. | Resolved |
| D8 | Can an issue start in any column, with a kind and priority? | Yes. The backend already takes them; the sheet asks for them. | Resolved |
| O1 | Stock Framework7's secondary text, red and selected sidebar row fall short of WCAG AA contrast (4.5:1). 35 of the 50 Projects stories fail axe on that alone. Accept, override those colours, or relax the check? | — | Open |
| O2 | Framework7 removes the outline from links and fields, so keyboard focus can't be seen. Restore a focus ring? | — | Open |
| O3 | The shell draws windows with an 18px corner; Framework7's iOS look is rounder (cards and lists 24px, sheets 32px). Should the shell's windows follow? | — | Open |
| O4 | A project's colour is given in turn (blue, purple, orange…). Should the person choose it? | — | Open |
| O5 | In a narrow window the board's columns sit one under another. Would paging sideways between columns be better? | — | Open |
| O6 | Issues in a column are ordered by priority, then age. Should they be reordered by hand? | — | Open |
| O7 | Agents can list, add and move issues and work on pages, but can't list or create projects, change an issue's other fields, or delete anything. Should they? | — | Open |
| O8 | The app imports all of Framework7 (about 960 KB of script, 510 KB of styles). Import only the parts it uses? | — | Open |

## Out of scope

- Assigning issues to people or agents, and anything that needs it (workload, "my issues").
- Due dates, estimates, sprints, labels, custom fields, and custom columns or workflows.
- Comments, mentions, attachments and activity history on issues or pages.
- Search and filters.
- Notifications outside the open window.
- Sharing, permissions and more than one person using the same workspace.
- Formatting in pages (headings, lists, links, Markdown): a page is plain text.
- Renaming a project or changing its key after it is made.
- Reordering, archiving or grouping projects.
- Import and export.
- Undo, other than being asked before something is lost.
