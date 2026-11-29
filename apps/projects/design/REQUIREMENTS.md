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

Pictures of the design go here once it is built.

## Decisions

None yet.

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
