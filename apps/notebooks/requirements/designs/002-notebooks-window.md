---
type: design
---

# Notebooks window

Design handover for the Notebooks window. The working prototype is [prototype/Notebooks.swift](../prototype/Notebooks.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through the swift-prototypes `capture.sh` and a small loop for the window-size states); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Notebooks --selftest`, 367 checks, all passing, plus `MEASURED known limit` lines that are not checks) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; rule IDs are cited as `NAV-05`, `LIST-03`… as the prototype's comments and the reviewer cite them. Its colours are the tokens in `tokens.css`, written out in the Swift. The designer did not re-read each rule page; the reviewer checked the images against the rulebook.
2. Apple's guidance, fetched with Sosumi: [Split views](https://developer.apple.com/design/human-interface-guidelines/split-views) (a third pane for content that has a list; navigate logically at narrow, compact and intermediate widths; persistently highlight the selection in each pane), [Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars) (no more than two levels; consider hiding the sidebar), [Text views](https://developer.apple.com/design/human-interface-guidelines/text-views) (long, editable text; keep useful text selectable) and [Searching](https://developer.apple.com/design/human-interface-guidelines/searching) (show the scope of a search; filter in place).
3. The structure of the finished [Skills](../../../skills/requirements/designs/002-skills-window.md) and [Calculator](../../../calculator/requirements/index.md) vaults: Library, list, detail; one-sentence field errors; alerts for destructive confirmation.

Where the repo departs from Apple on purpose (pre-Liquid Glass look, accessible red and blue), the repo wins.

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering, **live window input of any kind**. The prototype is a macOS app: text is set at the ramp's point sizes in the system font (the vos font, Inter, is not used). In `--render`, text fields, the text editor and scroll views are static stand-ins because `ImageRenderer` cannot draw AppKit controls, so images show layout, not live editing; the segmented control, menus, sheets and dialogs are hand-drawn so they render. The shortcuts (⌘N, ⌘O, ⌘E, Escape, Return, the arrow keys in Go to Note) and the autosave timer exist in the code and the engine behind them is tested, but no real key event was sent and no window was opened. Time is fixed (30 Nov 2026, 14:20) so every render repeats. Treat this as a well-checked proposal.

The design was made from the vault, the styleguide and Apple's guidance. The shipped app's source was not read for the design; one research pass at the start produced a plain-language brief of its behaviour, which seeded the stories and is not a specification.

## Discover

**Objective** (from the [index](../index.md)): let a person capture thoughts quickly and find their way back through links, tags and search without losing what they wrote; let an agent read and add to the same notes without breaking the person's links.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening Notebooks | See the notes with enough detail to choose one | [Browse notes](../stories/001-browse-notes.md) |
| Someone thinking on the page | Write, trust that it is kept | [Write a note](../stories/002-write-a-note.md), [Recover from a failure](../stories/016-recover-from-a-failure.md) |
| Someone reading back | Formatted text, tasks, links, tags | [Read a note](../stories/003-read-a-note.md), [Tick tasks](../stories/015-tick-tasks.md) |
| Someone building a web of notes | Link, see backlinks, browse tags, see the map | [Link notes](../stories/004-link-notes.md), [See what links here](../stories/005-see-what-links-here.md), [Tag and browse by tag](../stories/006-tag-and-browse-by-tag.md), [See the graph](../stories/014-see-the-graph.md) |
| Someone with many notes | Find one, jump to one, open today's | [Find a note](../stories/007-find-a-note.md), [Go to a note](../stories/008-go-to-a-note.md), [Open today's note](../stories/009-open-todays-note.md) |
| A tidy-minded person | Rename, bookmark, delete, keep notebooks | [Rename](../stories/010-rename-a-note.md), [Bookmark](../stories/011-bookmark-a-note.md), [Delete](../stories/012-delete-a-note.md), [Manage notebooks](../stories/013-manage-notebooks.md) |
| An agent | List, read, write, search | [Agent notes](001-agent-notes.md) |

**Context** (Judgement): a desktop window that opens wide and is resized freely, including down to a phone-sized column; pointer and keyboard first; light and dark.

**Conventions** (Judgement): the Notes and Files apps on iPadOS 16–17: a sidebar of places and tags, a list of rich rows, a reading pane; a pull-down menu for secondary actions; sheets for short forms; an alert before a delete.

**Constraints:** the limits in the index (title 120, text 200,000, query 200, results 50, switcher 8, excerpt 160, notebook name 60); text only; no folders; no undo on delete.

## Define

Principles (Judgement):

1. Browse by place, compare in a list rich enough to choose from, then read ([decision](../decisions/006-library-notes-note-three-columns.md)).
2. Writing is quiet: no Save, no Cancel; the footer says whether the text is kept, and a failure never costs typing ([decision](../decisions/004-save-automatically.md)).
3. Links and tags live in the text; the window shows them as links and chips, and the sidebar and the graph gather them ([decision](../decisions/001-notes-are-markdown.md)).
4. Say what a rename, delete or outside change will do to other notes before and after it does it.
5. An error is one sentence under the field it is about; a message belongs to the note it was about.
6. Fewer panes at narrower widths, never fewer functions (`LAYOUT-11`).

| Criterion | Tied to | Result |
| --- | --- | --- |
| Browse: order, time, excerpt rules, tile and daily glyph, counts | Story 001 | **Measured**, 14 checks |
| Write: autosave states, limit, New Note names, mode on open | Story 002 | **Measured**, 16 |
| Read: blocks, nesting, rule, code, raw HTML, repeated heading | Story 003 | **Measured**, 13 |
| Links: forms, case, code, missing, follow, notebook boundary | Story 004 | **Measured**, 10 |
| Backlinks | Story 005 | **Measured**, 7 |
| Tags: rules, counts, filter, fallbacks | Story 006 | **Measured**, 14 |
| Search: order, plain text, limits, scope | Story 007 | **Measured**, 10 |
| Go to Note: scoring, 8 rows, Make, Return, arrows | Story 008 | **Measured**, 13 plus 7 |
| Today, rename, bookmark, delete | Stories 009–012 | **Measured**, 5, 13, 4, 4 |
| Notebooks: rules, switch, add, delete, last one | Story 013 | **Measured**, 14 |
| Graph: dots, lines, repeatable layout | Story 014 | **Measured**, 10 |
| Tasks: order, code, tick, failure | Story 015 | **Measured**, 8 |
| Failure and outside changes: blocked leaving, deleted elsewhere (with rescue), agent write, conflict, debounce, messages | Story 016 | **Measured**, 11 plus 22 added by the reviews |
| Agent operations: list, read, write, search, errors, limits | Stories 017–020 | **Measured**, 36 |
| Text ≥ 4.5:1 on its real surface; graphics ≥ 3:1; both appearances | `COLOR-14/16`, accessibility NFR | **Measured**, 70 (table below) |
| Row height ≥ 44, inset 16, bar 50, section radius 10 | `LAYOUT-03/04/14` | **Measured by image** |
| Hit areas ≥ 44 | `A11Y-01`, `A11Y-02` | **Judgement**: the visual controls are smaller (segments 32 with the well, search field 36, chips about 24); the hit regions are widened in the code, vertically only for segments and chips so neighbours never overlap, and are not measured |
| Every control reachable by keyboard; announcements | Accessibility NFR | **Not tested** |

## Develop

Only the chosen option of each decision was built, except where it says otherwise. The alternatives were reasoned, not prototyped.

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | A list and a note; sidebar of notes and a note; Library, notes, note | Apple: a third pane when the middle level has a list; the Skills vault settled the same shape. **Judgement.** | Library → notes → note |
| Where the notebook is chosen | A picker at the top of the Library; notebooks as sidebar rows | **Built the picker.** Rows would give the sidebar two highlighted places (the notebook and All Notes) at once. **Judgement.** | A card at the top of the Library that opens a pull-down |
| What the Library holds | Notebooks and tags; the notebook's views and tags | All Notes, Today's Note, Bookmarked, Graph and the tags are views of one notebook; with the picker, the sidebar stays two levels deep (Apple, Sidebars). | Notebook card; Library (All Notes, Today’s Note, Bookmarked, Graph); Tags with counts |
| The list row | Title and a line; the rich row | A tile whose colour is the first tag, the title and star, two lines of excerpt, and a line of time and tags tell notes apart without opening them (`LIST-03`). The first review found titles cut to nine characters at 744 pt when the date shared the title line, so the time moved to the last line (**Reviewed**). | Rich row |
| Tile colour and glyph | One colour; a hash of the title; the first tag | A tag is the one thing the person chose, so notes that share it look alike, and the sidebar's tag rows use the same colour. Gray when untagged; a calendar glyph for a date title. | First tag; glyph and colour chosen so the glyph passes 3:1 (**Measured**, 20 checks) |
| Reading and writing | A separate full-window editor (as in Skills); inline modes | Autosave removes Save and Cancel, so a cover would only hide the list. Apple: a text view for long, editable text. **Judgement.** | Read and Write as a segmented control on the note ([decision](../decisions/007-read-and-write-are-two-modes.md)) |
| Saving | A Save button; autosave | A Save button invites losing a thought. Autosave with a visible status and a leave guard keeps the person in control. **Measured:** the debounce and the guard. | Autosave 0.8 s after typing stops ([decision](../decisions/004-save-automatically.md)) |
| Renaming | Edit the title in place; a sheet | **Built the sheet**: the rules, the count of notes that will change and the blocked case all fit a footer. In-place editing is an [open question](../index.md#open-questions). | Rename… in the note's More menu, a form sheet |
| Where the title shows | In the bar and in the text; once, in the text | The first review found it twice, costing about 90 pt on a landscape phone (**Reviewed**). | Once, in the text; the bar carries only back, star and More |
| The graph | Its own column; a modal; in place of the note | A graph is a way of finding a note, so it takes the note's place and the list stays beside it; choosing a dot opens the note. | Library entry; detail column |
| Go to a note | A popover; a sheet near the top | It is a quick, keyboard-first jump; a sheet near the top with the field first. | Sheet, ⌘O |
| Delete | An action sheet; an alert | Apple: an alert for a destructive confirmation (`MODAL-12`); no undo, so the alert says what stays. | Alert for a note and for a notebook |
| An outside change to a note being written | Overwrite silently; merge; ask | Silent overwrite loses text. Merging is out of scope. The first review found that keeping the person's text and saving it later replaced the agent's text with no choice; the second found the choice could still be skipped by navigating away (**Reviewed**). | A notice with Keep Mine and Use Theirs; autosave pauses and leaving is blocked until chosen |
| A note deleted while it is being written | Drop the text; keep it | The second review found the typing was lost (**Reviewed**). | The text is kept; Save as New Note (under a free title) or Discard, and leaving is blocked until chosen |
| The note's ground | The grouped grey like the list and sidebar; the primary ground (white) | A note is a long reading and writing surface, not a stack of cards, and Apple Notes sets its note on the primary ground. On grouped grey the code block, chips and quote read as grey on grey (**Judgement**, from looking at the render). | The note pane (Read, Write, its empty and failed states) is on the primary ground; the graph stays a card on the grouped ground; cards inside a note (Linked from, the notice) use the secondary fill because the grouped-row white would vanish on white |
| Surfaces in dark | Everything one dark gray; a raised surface for floating things | The first review measured menus and alerts at 1.0:1 against the window (**Reviewed**). | Menus, alerts and the toast use the raised tertiary surface; sheets sit on the grouped surface with a dim behind them |
| Narrow widths | Three columns always; hide the Library; stack | Same breakpoints as Skills. | Three columns at ≥900, Library behind a button 700–899, stack below 700 |

## The design

<img src="images/notebooks-window-main-light.png" width="720" alt="Notebooks at 1000 by 660, light: the Library with the Projects notebook card, All Notes, Today’s Note, Bookmarked, Graph and tags; the list of notes with tiles, stars and excerpts; Launch plan open in Read with its tag chips, tasks, a highlighted quote and a link to a note that does not exist yet drawn dotted">
<img src="images/notebooks-window-main-dark.png" width="720" alt="The same window, dark">

<img src="images/notebooks-window-write-light.png" width="520" alt="Write mode, light: the note's Markdown in a monospaced text area, with the footer showing Saved, the line count and the character count">
<img src="images/notebooks-window-graph-dark.png" width="520" alt="The Graph chosen in the Library, dark: notes as coloured dots joined by lines for their links, with the count of notes and links above">
<img src="images/notebooks-window-switcher-dark.png" width="520" alt="Go to Note, dark: a field with lau typed, Launch plan marked for Return, and a last row Make lau">

<img src="images/notebooks-window-menu-notebook-light.png" width="360" alt="The notebook pull-down under its card: Projects checked, Journal, Recipes, New Notebook, and Delete Projects in red">
<img src="images/notebooks-window-rename-error-light.png" width="360" alt="Rename Note sheet with a title containing square brackets: the title is red and one sentence under it says what a title cannot contain; Save is off">
<img src="images/notebooks-window-ext-write-dark.png" width="360" alt="A conflict, dark: while the person has unsaved edits an agent changed the note; a notice offers Keep Mine and Use Theirs">
<img src="images/notebooks-window-delete-note-light.png" width="360" alt="Delete alert for Glossary: links to it stay and lead to a new note; Cancel leads, Delete trails in red">

<img src="images/notebooks-ipad-11-light.png" width="260" alt="iPad 11 inch portrait, light: the Library is hidden behind a button; the list and the note share the width">
<img src="images/notebooks-ipad-11-sidebar-dark.png" width="260" alt="The same size with the Library shown over the list, dark">
<img src="images/notebooks-iphone-sidebar-dark.png" width="200" alt="iPhone: the Library as the first screen of a stack, dark">
<img src="images/notebooks-iphone-list-light.png" width="200" alt="iPhone: the list with chevrons and a back button to Notebooks">
<img src="images/notebooks-iphone-light.png" width="200" alt="iPhone: Launch plan in Read with a back button to All Notes">
<img src="images/notebooks-iphone-savefail-dark.png" width="200" alt="iPhone: a failed save, dark: a banner says VOS did not answer, the footer says Couldn’t save in red, the text is still there">

More states, each in light and dark (replace `light` with `dark`): [Write on a new empty note](images/notebooks-window-write-empty-light.png), [Read of an empty note with its backlinks](images/notebooks-window-read-empty-light.png), [following a missing link](images/notebooks-window-follow-missing-light.png), [formatting: italic, strike, nested numbers, raw HTML shown as text](images/notebooks-window-formatting-light.png), [a tag chosen](images/notebooks-window-tag-light.png), [Bookmarked](images/notebooks-window-bookmarked-light.png), [a bookmark removed while in Bookmarked](images/notebooks-window-unbookmark-light.png), [search](images/notebooks-window-search-light.png), [no results](images/notebooks-window-search-none-light.png), [the graph with the open note ringed](images/notebooks-window-graph-selected-light.png), [an empty graph](images/notebooks-window-graph-empty-light.png), [Go to Note making a name](images/notebooks-window-switcher-make-light.png), [Go to Note in an empty notebook](images/notebooks-window-switcher-empty-light.png), [New Notebook with a duplicate name](images/notebooks-window-newnotebook-error-light.png), [rename sheet](images/notebooks-window-rename-light.png), [a note renamed, links followed](images/notebooks-window-rename-done-light.png), [rename blocked by a failed save](images/notebooks-window-rename-blocked-light.png), [delete notebook](images/notebooks-window-delete-notebook-light.png), [after a delete](images/notebooks-window-delete-done-light.png), [More menus](images/notebooks-window-menu-note-light.png) ([list](images/notebooks-window-menu-list-light.png), [single notebook](images/notebooks-window-menu-single-light.png)), [open note deleted elsewhere](images/notebooks-window-ext-delete-light.png), [over the limit](images/notebooks-window-overlimit-light.png), [a task ticked](images/notebooks-window-tick-light.png), [a tick that failed](images/notebooks-window-tick-fail-light.png), [an agent's write while reading](images/notebooks-window-agent-read-light.png), [a note deleted while being written](images/notebooks-window-ext-delete-unsaved-light.png) ([phone](images/notebooks-iphone-orphan-light.png)), [Today’s Note made](images/notebooks-window-today-new-light.png), [another notebook](images/notebooks-window-journal-light.png), [copied](images/notebooks-window-copied-light.png), [empty](images/notebooks-window-empty-light.png), [load failed](images/notebooks-window-loadfail-light.png), [landscape](images/notebooks-iphone-landscape-light.png), [iPad mini](images/notebooks-ipad-mini-light.png), [iPad 13"](images/notebooks-ipad-13-light.png), [minimum 360×420](images/notebooks-min-light.png), [minimum Write](images/notebooks-min-write-light.png), [minimum graph](images/notebooks-min-graph-light.png), [minimum Go to Note](images/notebooks-min-switcher-light.png), [phone conflict](images/notebooks-iphone-conflict-light.png), [phone Write](images/notebooks-iphone-write-light.png), [phone rename error](images/notebooks-iphone-rename-error-light.png), [phone delete](images/notebooks-iphone-delete-note-light.png), [phone empty](images/notebooks-iphone-empty-light.png), [phone load failed](images/notebooks-iphone-loadfail-light.png), [phone More](images/notebooks-iphone-menu-note-light.png), [phone note deleted elsewhere](images/notebooks-iphone-ext-delete-light.png), [phone graph](images/notebooks-iphone-graph-light.png), [phone Go to Note](images/notebooks-iphone-switcher-light.png).

**Screens.**

- **Library** (`NAV-05`, `TYPE-13`): Large Title "Notebooks"; a Headline "Notebook" group with one card (tile, name, count, up-down chevrons) that opens a pull-down of every notebook with New Notebook and Delete; a "Library" group with All Notes, Today’s Note (an action, so it is never highlighted), Bookmarked and Graph; a "Tags" group with one row per tag, a tile in the tag's colour with `#`, and a count. The chosen row is a tint-filled pill.
- **Notes list** (`LIST-03`, `LAYOUT-03/04`): the title is the Library entry; More and New Note trail; search under it (`NAV-14`); a "12 notes" count; rich rows on one inset-grouped card, the open note a full-width tint row. While searching, the title is "Search", the count names the notebook, and each row shows the line that matched.
- **Note, Read:** a bar with star and More (and a back button when narrow); a Read and Write switch; the title once in Title weight; "Changed 13:40"; tag chips; the rendered text; **Linked from**, a card of notes that link here with the line that mentions it, or one sentence saying how to link.
- **Note, Write:** the title, a monospaced text area, a footer that shows the save state at left and the line and character counts at right, and turns red with "Couldn’t save" or the count against the limit.
- **Graph:** in the note's place; a count of notes and links; dots in the tag colour with an outline, labels, the open note ringed.
- **Go to Note, sheets, alerts, menus:** as in Develop.

**Never changes:** a 50 pt bar (`NAV-07`), plain tint bar items (`NAV-10`), Cancel leading and the confirming action trailing (`NAV-11`), 44 pt rows with 16 pt insets, one-sentence errors as footers, destructive items red and last, a notice or error banner at the top of the note with the text still visible.

**Flexes:** column widths (sidebar `min(280, max(200, w × 0.286))`, 280 at 1000; list `min(340, max(280, w × 0.34))`, 340 at 1000 and 280 to 306 at 700–899; both shrink toward the kit minimums); at 700–899 the Library hides behind a `sidebar.leading` button and opens over the list with a dim; below 700 the columns become a stack with back buttons, falling back to "Back" when the name would not fit (`NAV-09`); sheets and the switcher are 540 wide at most and sit at the top on a narrow window.

**Selection rule** (`NAV-02`): a note that is open is in the list, with two exceptions the design accepts. Choosing a tag that excludes it closes it (after saving what was typed); removing the bookmark of the note open in Bookmarked leaves it listed until another entry is chosen; a tag nobody carries any more returns to All Notes (**Measured**). While searching, the list is the search result, so an open note that does not match is not shown; after another note is opened, the first one leaves a view it no longer belongs to.

**Colours** (**Measured**, composited over the real surface):

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on grouped | 18.82 | 17.01 |
| Secondary label on grouped / on row | 4.85 / 5.16 | 5.95 / 5.27 |
| Secondary label on the search field | 4.60 | 5.26 |
| Tint text on grouped / on row | 4.99 / 5.57 | 6.01 / 4.92 |
| Red text on grouped / on row / on a menu | 4.83 / 5.38 / 5.38 | 6.03 / 4.94 / 4.94 |
| White on the selected-row tint fill | 5.57 | 5.31 |
| Bookmark star on grouped / on row | 4.66 / 5.20 | 8.28 / 6.78 |
| Label under `==highlight==` (30% amber) | 16.90 | 7.83 |
| Note text on the primary ground | 21.00 | 17.01 |
| Tag chip text in the note (fill3 over the primary ground) | 18.21 | 12.84 |
| Label under `==highlight==` over the primary ground | 18.33 | 7.83 |
| Missing-link text in the note (secondary label on the primary ground) | 5.16 | 5.95 |
| Linked-from title / subtitle on the secondary card | 18.82 / 4.85 | 13.94 / 5.27 |
| Graph dot outline and link lines on the graph card | 5.16 | 5.27 |
| Glyph on each of ten tiles (white or black, whichever is higher) | all ≥ 3 | all ≥ 3 |
| Tint glyph on the marked row of Go to Note (graphic) | 5.06 | 4.04 |
| Label on a menu surface / red on a menu surface | 21.00 / 5.38 | 13.94 / 4.94 |

| State | Why |
| --- | --- |
| Library | Default; All Notes chosen; the notebook card says how many notes |
| Empty notebook | One empty state in the list that says what a note is and offers New Note; the Library shows zero counts and the note pane stays blank rather than repeat it |
| No results | Names the notebook and the search text so a typo is visible |
| Load failed | A reason and Try Again, once (in the list, or on the first screen of a stack), because VOS not answering is not something the person can fix |
| Read | Content first; Write one tap away; tasks tickable |
| Empty note, Read | "Nothing Written", pointing to Write, with backlinks still listed |
| Write | Footer shows Saved, Edited, Saving…; a new empty note opens here with a hint |
| Save failed | A banner above the text; the footer is red; the text stays; leaving is blocked; typing clears the banner |
| Over the limit | The footer shows the count against the limit and a message says why nothing is saved |
| Conflict | A notice that says what each choice does, with Keep Mine and Use Theirs; autosave pauses and leaving is blocked until the person chooses |
| Deleted elsewhere | The note closes and the list (or the first screen at narrow widths) names it; unsaved text is kept with Save as New Note and Discard |
| Delete, Delete notebook | Alert: Cancel leading, Delete trailing and red; the notebook alert says its notes are deleted with it |
| Rename | A sheet; one-sentence error; Save off until valid; says how many other notes change; says why when a failed save blocks it |
| Missing link | Fainter and dotted; following it makes the note and opens Write |
| Copied | A short confirmation at the foot of the note |
| Long content | Nothing is wider than the screen: prose wraps, titles, tags and notebook names are cut with an ellipsis, code and tables scroll inside their own box, Write wraps every line (decision 012) |

**Long content** (decision 012; the phone states also in dark, replace `light` with `dark`). One note has a title at the 120-character limit, a very long unbroken run, a heading that is one long word, a long URL, a long link label, a task and a quote that are long runs, and a tag too long for any chip; a second note, Wide content, has a code block and a table wider than the screen; the notebook has a name at the 60-character limit. Nothing is wider than the screen.

<img src="images/notebooks-iphone-longcontent-light.png" width="200" alt="iPhone, light, the long-content note in Read: the title wraps over five lines, the long tag chip ends in an ellipsis, the unbroken run, the long heading, the URL and the link label wrap inside the screen">
<img src="images/notebooks-iphone-longcontent-code-light.png" width="200" alt="iPhone, light, the Wide content note: the code block and the table keep their lines and are clipped at the box edge with a scroll indicator under each, and the prose around them wraps">
<img src="images/notebooks-iphone-longcontent-write-light.png" width="200" alt="iPhone, light, Write: the title is cut to two lines with an ellipsis, and every line of the text wraps, the unbroken runs included, with the footer below">
<img src="images/notebooks-iphone-longcontent-list-light.png" width="200" alt="iPhone, light, the list: the long title is cut with an ellipsis in its row, as are the excerpt and the line of time and tags">
<img src="images/notebooks-iphone-longcontent-sidebar-light.png" width="200" alt="iPhone, light, the Library: the 60-character notebook name and the long tag are cut with an ellipsis in their rows">
<img src="images/notebooks-iphone-longcontent-search-light.png" width="200" alt="iPhone, light: a very long search term, cut at the start in the field so its end stays in view, and the Nothing Found message wrapping inside the screen">
<img src="images/notebooks-min-longcontent-light.png" width="200" alt="Minimum 360 by 420, light: the long-content note; nothing runs past the right edge">
<img src="images/notebooks-min-longcontent-code-light.png" width="200" alt="Minimum 360 by 420, light: the Wide content note with its clipped code block and table">
<img src="images/notebooks-min-longcontent-write-light.png" width="200" alt="Minimum 360 by 420, light, Write with the long-content note">
<img src="images/notebooks-window-longcontent-light.png" width="520" alt="The wide window with the long-content note open: the notebook name and the long tag are cut in the Library, the title is cut in its list row, the title wraps in full in Read">
<img src="images/notebooks-window-longcontent-code-light.png" width="520" alt="The wide window with the Wide content note open: the code block and the table scroll inside their boxes">

## Verify

**Self-test (Measured):** 336 checks pass: 202 on the story criteria and agent operations, 58 added from the two reviews, 70 on contrast and graphics, 6 on selection rules. Defects the self-test or the build found on the way: the first draft's tests expected the wrong order for notes sharing a tag, counted nine edges where the layout pairs make ten, and assumed a fence marker in the middle of a line closes a code block; the layout of the graph left isolated notes far from the rest and was replaced by a cooled force layout kept inside the frame. Defects the first review found that the self-test had missed are in the next section.

**Live input:** not driven. No window was opened and no key event sent (other agents share the screen). Shortcuts and the autosave timer exist in the code and are not exercised with real events.

**Graph labels (Measured, by the self-test's geometry, not asserted):** pairs of node labels that overlap on the sample notebook of twelve notes: 1 in the 1000×660 window's graph card, 1 on iPhone, 2 at 360×420. They are visible in the renders ("Customer calls" against "Reading list").

**Reproduce the images:** build with `swiftc -parse-as-library -swift-version 5 -O Notebooks.swift -o Notebooks`; window-size images are `--render <png> --size 1000x660 --appearance light|dark --keys '<keys>'` and the main state is `many,select:Launch plan`; device images are the swift-prototypes `scripts/capture.sh` with `MAIN_KEYS='many,select:Launch plan'`, `MIN=360x420`, the default devices, and `STATES` made of keys with no spaces (for example `write:many,select:Home,write`, `conflict:many,select:Ideas,write,edited,agentwrite`, `orphan:many,select:Ideas,write,edited,ext-delete:Ideas`). The scratch build and the loop are not kept in the repository.

**Layout (Measured by image):** window 1000×660, iPhone 393×852, landscape 852×393, iPad mini 744×1133, iPad 11" 834×1194, iPad 13" 1032×1376, minimum 360×420, light and dark; menus, sheets and dialogs are rendered from the column that owns their button.

| Width | Columns | Library | Notes |
| --- | --- | --- | --- |
| 1000, 1032 | three | sidebar | All three fit; titles in the list are cut only past about 18 characters |
| 834, 744, 852 | two | behind a button, opens over the list | The graph and the note share the second column |
| 393, 360 | one at a time | first screen of a stack | Back buttons name where they go, or "Back" |

## External review

Two read-only reviewers (Opus) were told not to read the shipped app or any app's source. The first reviewed the prototype against the stories, the decisions and the styleguide, ran its own probes against a copy of the engine, and looked at the images. Its findings and dispositions:

| Finding | Disposition |
| --- | --- |
| P1. Choosing a tag discarded the text being typed (no save first) | Fixed: leaving always saves first and a failing save blocks it; tested (R1) |
| P2. Removing a bookmark in Bookmarked, or an agent removing the last use of a tag, left the list empty with a note open | Fixed: the open note stays listed until another entry is chosen; tested |
| P2. Reading ignored the code and tag rules: `` `[[x]]` `` was a link, `#42` a tag | Fixed: matching runs on masked text and all-digit tags are skipped; tested at the rendered-text level |
| P2. Rename: a leading `# Old` heading stayed; self-links were skipped; no failure path; a blocked rename did nothing silently | Fixed: heading follows, self-links change, a failed save or host blocks it and the sheet says why; tested |
| P2. Autosave fired per keystroke, mid-typing; an agent's write then lost the person's edits or the agent's text without a choice | Fixed: a debounce tested at 0.5, 1.0 and 1.5 s; Keep Mine and Use Theirs with autosave paused; stories 016 and decision 004 updated |
| P2. Messages outlived their cause; the deleted-elsewhere message was never seen at narrow widths | Fixed: cleared on opening another note and when the text is fixed; shown on the list at narrow widths |
| P2. Go to Note: Return did nothing and arrows did not move | Fixed in the model and wired in the view (`onSubmit`, arrow keys); the key events themselves were not sent |
| P2. Some device images showed the wrong state (the capture script splits states on spaces) | Fixed: states use space-free titles; every image re-rendered |
| P2. The load-failure screen appeared twice | Fixed: once |
| P2. Targets under 44 pt (task button 28, chips 26, clear-search 36, segments 40) | Fixed in the hit regions, **Judgement**: the visible controls keep their iPadOS sizes; not measured |
| P2. Graph dots failed 3:1 against the card; labels overlap at narrow widths | Dots fixed with a 1.5 pt outline (5.16 / 5.27, **Measured**). Overlap **open**: seen on the phone and the minimum renders, not counted; see Known limits |
| P2. Menus, alerts and sheets had no layering in dark (1.0:1) | Fixed for menus, alerts and the toast (raised surface); sheets and the switcher stay on grouped with a dim, **Judgement** |
| P3. Bar titles floated 11 pt high with no bar items | Fixed: the bar is always 50 pt |
| P3. The title appeared twice; the switch costs height | Fixed: once, in the text. The switch stays under the bar (**accepted**: the bar is crowded at 393 pt, **Judgement**) |
| P3. The notebook menu covered its button and overhung the sidebar | Fixed: positioned under the card, 250 pt wide (the shared menu width) |
| P3. A title hit showed the `# Title` heading as its snippet | Fixed; tested |
| P3. Excerpts repeat tags that sit on the next line | **Accepted**: the excerpt is a line of the note ([story](../stories/001-browse-notes.md)) |
| P3. Titles cut to nine characters at 744–834 pt | Fixed: time moved to the meta line |
| P3. Today's Note took two taps | Fixed: a Library row |
| P3. Wording: "host", "Your text is still here" on a tick, "Changed Yesterday", an ellipsis on Delete, "0 links in", "Error:" before non-errors, sidebar title "Notes" | Fixed: "VOS didn’t answer", a task-specific message, lower-case "yesterday", no ellipsis, "n notes link here", "Notice:" for notices, title "Notebooks" |
| P3. Switcher used a bolt glyph; star colour differs in bar and list; tile glyphs mix black and white | Glyph fixed. The rest **accepted**: bar items are tint (`NAV-10`), the list star is amber for contrast; glyph colour follows the 3:1 rule |
| P3. `- [x]<tab>A` was not a task in the reader but was in the toggler | Fixed; tested |
| P3. An empty `tag` in `list_notes` returned nothing | Fixed; tested |
| P3. New Note stays "Untitled" however the person starts | **Open question** in the index |
| Not demonstrated: reconnect refresh; italic, strike, raw HTML; missing link follow; backlinks of a made note; tag fallback; Make in an empty notebook; today made; rename result and block; unbookmark; delete result; delete disabled; empty graph; tick; failed tick; agent write while reading | All now have an image or a test, except the reconnect refresh (**Judgement**, not shown) and the tag fallback (**Measured** only) |

The second reviewer's findings follow in [Second review](#second-review).

## Second review

A second Opus reviewer, with the same rules, checked the fixes, probed the engine again, and re-rendered 24 of the embedded images from the current Swift (**24 of 24 byte-identical**, including phone, minimum-size and dark ones; renders are deterministic). It confirmed every number in the colour table. Its findings, and what was done after them (the images were then re-rendered from the final Swift):

| Finding | Disposition |
| --- | --- |
| P1. A note deleted elsewhere threw away unsaved typing | Fixed: the text is kept, with Save as New Note and Discard; leaving is blocked until chosen; tested (S1) |
| P2. Keep Mine and Use Theirs could be skipped by navigating away, which quietly saved the person's text over the agent's | Fixed: leaving is blocked until chosen; story 016 and the handover say so; tested |
| P2. A failed-tick message outlived its note, the notebook change and a library choice | Fixed in delete, switch notebook, add and delete notebook, choose library and graph; tested (S2) |
| P2. An agent removing the last use of a tag left an idle window on an empty tag view | Fixed: the window falls back to All Notes; tested (S3) |
| P2. Search snippets were never cut (a 1,006-character excerpt) | Fixed: 160 characters; tested (S4) |
| P2. The API proposal did not match the engine (search example, `linkedFrom` order, append rules) | Fixed: the proposal text and the engine now agree and the new cases are tested (S5) |
| P2. Following `[[ ]]` made a note with a blank title | Fixed: `[[ ]]` is not a link and `follow` ignores a blank target; tested (S6) |
| P2. Phone list chevrons floated after the text | Fixed: the text column fills the row |
| P2. The back button said "Notes" but led to "Notebooks" | Fixed |
| P2. Tint "Make" text on the marked row in dark was 4.04:1 | Fixed: the text is the primary label; the tint glyph is a graphic (5.06 / 4.04 against 3:1, **Measured**) |
| P2. Graph labels overlap in the hero image, no numbers; bolt glyph still on a menu item; "Untitled" question missing; stale merge-or-ask question | Overlap: numbers added (Verify) and still **open**; glyph fixed; both questions fixed in the index |
| P3. Bold or italic that spans a link or tag shows its marks; double-backtick code and `~~~` fences are not code | **Open**, recorded in Known limits |
| P3. Over the limit, each keystroke cleared the message | Fixed: a failed state at once; tested (S7) |
| P3. Two weak tests (retry, the rename sheet's count) | Fixed: the retry test removed, the count tested through `renameImpact` (S8) |
| P3. 44 pt task targets overlapped the next task | Fixed: task rows are 44 pt tall. The chips' widened hit areas still overlap when they wrap (**accepted**, Known limits) |
| P3. The open note is not always in the list | **Accepted**, written as two exceptions in the selection rule |
| P3. The Write hint existed only in the render stand-in | Fixed: the live text area shows it when empty |
| P3. Dead code that dropped a draft | Removed |
| P3. Design 002's Related list omitted decision 005 | Fixed |
| P3. Wording: a bare "Use 120 characters or fewer." for a link; the deleted-elsewhere message used the event's capitals; "Journal" as a placeholder; the delete alert; "host" in two stories; the conflict notice | Fixed: each message and placeholder changed; tested where it is logic (S9, S1) |


## Sizes and the shared component spec

A consistency pass (see [the finding below](#consistency-pass)) brought every size in the window to the cross-app component spec. Rule IDs are the [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md)'s; the sizes are **Measured by image** (re-rendered from the Swift) and by the code, not by the self-test, which asserts no size.

| Part | Size | Rule |
| --- | --- | --- |
| Navigation bar | 50, title centred, glyph items 19 regular, text items Body, hit 44 × 44 | `NAV-07`, `TYPE-08`, `NAV-10` |
| Large title "Notebooks" | 34 bold, leading 24, 4 below before the "Notebook" header | `TYPE-07` |
| Sidebar header | Headline 17 semibold, h24, top 22, bottom 4 | `TYPE-13` |
| Sidebar row | min 44, selection pill inset 12, row h12, glyph 17 in a 24 frame (or a 29 tag tile), 10 to the title, count Body label2 | `NAV-05`, `LIST-05`, `TYPE-19` |
| Notebook card | 52, radius 10, 29 tile, up-down chevrons label3 | `LIST-04` |
| Rows (Linked from) | min 44, h16, v10, line gap 2, chevron 13 semibold label3 | `LAYOUT-03/04`, `TYPE-09/10/11` |
| Note row | min 44 (renders 44 / about 60 / about 78), `HStack(alignment: .top)`, 29 tile, line gap 2, v10, star 13, separator at 57 | `LIST-09`, `LIST-11` |
| Tag chip | Footnote 13, h10 v4, capsule `fill3`; hit 44 (v10 widened vertically) | `LAYOUT-02`, `A11Y-01` |
| Search field | drawn 36, radius 10, `fill4`, Body; field hit 44 (inset 4); clear button 44 × 44 | `COLOR-17`, `A11Y-01` |
| Read / Write control | drawn 32 (segments 28 + 2 pt well), well radius 8 on `fill2`, thumb radius 6 with its shadow, labels 13 medium, selected 13 semibold; hit 44 added vertically only; h16, b8 under the bar | `A11Y-01/02`, `LAYOUT-15` |
| Detail column | padding h16, top 8, bottom 24; sections 24 apart; note title 28 bold; Markdown H1 22 bold, H2 20, H3 17 semibold; text at most 640 | `LAYOUT-05`, `TYPE-21`, `TYPE-36` |
| Banner | radius 14, padding 14, `groupedRow` with a 0.5 `sep` stroke, Subheadline text, plain tint actions Body 600 (44 tall) | `FEED-16/17` |
| Toast | 44, radius 14, 0.5 stroke, popover shadow | `FEED-18/19` |
| Sheet | `min(540, w − 32)`, radius 14, bar 50, body h16 t8 b20, label column 96, sections 24 apart | `MODAL-16/18`, `FORM-05` |
| Alert | 270 wide, radius 14, Headline title, Footnote message, 44 buttons, Cancel leading | `MODAL-09` to `MODAL-13` |
| Pull-down menu | 250 wide, radius 14, rows 44, Body title with a 17 trailing glyph | `MENU-13` |
| Columns | sidebar `min(280, max(200, w × 0.286))`, content `min(340, max(280, w × 0.34))` (the shared width), one column below 700, overlay sidebar 280 | `LAYOUT-10/13` |

Standard controls follow the iPadOS look with no contrast-driven stroke or darker fill: the segmented control's thumb has no outline, and the notebook card's chevrons are label3 like every other chevron. Their contrast is reported under Known limits, not patched. One outline stays because it is data, not a control: the 1.5 pt outline on graph dots (a graphic, tested at 3:1). The white ring that a note tile wore on the highlighted row is gone: selection is the row highlight alone, and the tile's contrast against the fill is reported under Known limits.

At narrow widths nothing needed to turn glyph-only: the window has no labelled action buttons (its actions are bar glyphs and a pull-down), and the banner's two text actions fit at the 360 minimum.

## Consistency pass

A cross-app audit of the fourteen prototypes found Notebooks out of family in a few sizes: a 40 pt segmented control (36 + the well, a fifth taller than Apple's 32), 42 pt tag-chip hit areas, 24 pt tiles in the Tags and Go to Note rows beside 29 pt tiles elsewhere, a 12 pt star under the 13 pt floor, 8 pt rows, 20 and 28 pt section gaps, a 64 pt form-label column, 280 pt alerts, 270 and 256 pt menus and a 320 pt list column. Read as a set with the other apps, those were the "huge" parts. Disposition of that pass:

| Finding | Disposition |
| --- | --- |
| Segmented control 40 pt drawn | **Fixed**: 32 drawn, hit 44 vertically only |
| Search field hit area 36 | **Fixed**: hit 44, drawing unchanged |
| Tag chip hit 42 | **Fixed**: 44 |
| The shared row (Linked from) at v8 with a 1 pt line gap | **Fixed**: v10, line gap 2 (the note rows already were) |
| Tag and switcher tiles 24 pt, sidebar glyphs at the macOS default size | **Fixed**: 29 pt tiles (glyph 13.9), sidebar glyphs 17 pt |
| Star 12 pt, Markdown H1 22 semibold | **Fixed**: 13 pt; 22 bold (`TYPE-21`) |
| Section gaps 20 and 28; form label column 64 | **Fixed**: 24 and 24; 96 |
| Alert 280, menus 270 and 256, list column 320 | **Fixed**: 270, 250, 250, and the list column `min(300, max(220, w × 0.306))` |
| Banner without the shared 0.5 stroke and with Body (not 600) actions | **Fixed**: stroke and Body 600 |
| Contrast-driven extras on standard controls (label2 chevrons on the notebook card) | **Removed** as decided: standard look. The ratios Apple's own controls have are in Known limits |
| Notebook card 52, status bar 36, graph dots, task checkboxes, switcher field | **Accepted**: Notebooks' own parts, not in the spec |

Side effect of the first pass: at 1000 pt the list column was 20 pt narrower, so one more excerpt is cut with an ellipsis and a meta line such as "Yesterday · #meetings · #project" is cut after the second tag (it fits at 393 pt). Nothing is clipped or overlaps. The self-test is unchanged at 336 passing checks and now prints the known-limit contrast figures as `MEASURED` lines. Every image was re-rendered from the changed Swift; before that the recipe was proved by re-rendering all 130 committed images from the committed Swift, byte-identical.

### Final consistency pass

Two user-approved decisions were applied to every app. Disposition for Notebooks:

| Finding | Disposition |
| --- | --- |
| Content column `min(300, max(220, w × 0.306))` was too narrow for dense lists | **Fixed**: `min(340, max(280, w × 0.34))`, also used for the list at 700–899 pt. Excerpts and meta lines fit better at 1000 pt (the meta line of Meeting notes now shows all of "#meetings · #project"); no row wrapped or broke, so no row change was needed |
| White 1.5 pt ring round the note tile on the highlighted row | **Removed**: selection is the row highlight alone (`IconTile` no longer has a selected state). The graph-dot outline is data and stays. Low contrast of tile against fill is **Measured** in Known limits |

The self-test still passes all 336 checks and prints one more `MEASURED known limit` line per appearance. Before changing the Swift the recipe was proved by re-rendering all 130 committed images byte-identical; then every image was re-rendered from the changed Swift into `designs/images/` (92 changed, 38 identical because the column width and the tile ring do not show in them).

### Note ground pass

The user asked whether the note should be on a grey background.

| Finding | Disposition |
| --- | --- |
| The note pane sat on the grouped grey, so the code block, chips and quote read grey on grey and the note looked like part of the list rather than a page | **Fixed**: the note (Read and Write, with its empty and failed states) is on the primary ground, as Apple Notes sets it. The graph and the sidebar and list stay on the grouped ground |
| Cards inside the note would vanish: the grouped-row fill is white, the same as the new ground | **Fixed**: inside the note the Linked from section and the conflict and deleted notices use the secondary fill (`secondarySystemBackground`); the Read/Write control and the chips keep their standard fills, which read on white |
| Dark appearance | **No visible change**: the shared dark tokens give the primary and grouped grounds the same 1c1c1e, so the 54 images that changed are all light. A true black primary would be a token change for every app (**Open**) |

The self-test passes all 350 checks (14 new pairs for the note on the primary ground, light and dark) and prints one more `MEASURED known limit` for the selected segment's thumb against its well on the primary ground (**1.21:1** light). The recipe was proved first (130 of 130 identical), then all 130 images were re-rendered into `designs/images/`; git shows 54 changed (all light) and the other 76 are identical. The Linked from card sits below the fold of every render (the renders show the top of the note), so its fill is **Measured** by the self-test only, not seen in an image.

### Long content pass

The user asked that problems found in a built app are settled in the design first. The Skills page's first phone build let one long unbroken word or URL make the page pan and scale sideways, because the Skills design had no rule for content wider than the screen. Notebooks has the same exposure (a note is written by people and agents), so the rule is settled here before any build.

| Finding | Disposition |
| --- | --- |
| **Gap in the design:** nothing said what happens to content wider than the screen: a long unbroken run or URL, a wide code block or table, a long link label, a tag too long for a chip, a title or notebook name at its limit, or a long search term | **Fixed in the design:** a no-sideways-overflow requirement in the index, new criteria on stories 001, 002, 003, 004, 006, 007, 013 and 014, and [decision 012](../decisions/012-long-content-stays-inside-its-box.md). Prose wraps anywhere; titles in rows, tags and notebook names are cut with an ellipsis; code and tables scroll inside their own box; Write wraps every line; pinch zoom stays available |
| Read had no tables: a pipe table showed as a paragraph of pipes, and there was nothing to scroll | **Fixed:** a run of lines that start with `\|` is one table block; story 003 now lists tables. The table keeps its lines and scrolls inside its box |
| A fenced code line wrapped in Read, which changes what code says | **Fixed:** code blocks scroll inside their own box (a static clipped stand-in with a scroll indicator in `--render`; the live window uses a horizontal scroll view). 22 existing images that show a code block changed by a few points of height |
| A tag chip wider than its line would have been placed past the edge | **Fixed:** `flowPlacement` cuts a chip to its line and wraps the rest; checked at five widths |
| A long search term ran off the field | **Fixed:** the field shows one line cut at the start, so the end stays in view; the empty-result message wraps |
| Graph labels and the overlaps between them | **Unchanged and still open:** labels are cut at 96 pt, but pairs of labels still overlap on the sample notebook (see Known limits) |

The self-test passes all 367 checks (17 new, named `OVF`: the long-content fixtures at the limits, which blocks wrap and which scroll, the table block, chip placement at five widths, the `longcontent`, `longcontent-code` and `longsearch` states). The recipe was proved first (all 130 committed images reproduced byte-identically from the committed Swift); then all 130 were re-rendered from the changed Swift, 22 changed, and 17 new long-content images were added (`--keys longcontent`, `longcontent-code`, `longcontent,write`, `longcontent,col:content`, `longcontent,col:sidebar`, `longcontent,longsearch`).

## Handoff specs

- **Layout:** `ui-split-view` with `sidebar`, `content` and `detail` slots (`LAYOUT-13`); one column below 700; the Library behind a button at 700–899 (Apple: ensure it is possible to navigate between panes in a logical way at narrow and intermediate widths).
- **Platform controls to use:** `ui-list variant="sidebar"` and `insetGrouped`, `ui-row` with `icon` and `icon-color` for tiles, `ui-section` with `footer-tone="error"`, `ui-empty-state`, `ui-banner` (with actions), `ui-alert`, a pull-down menu, `ui-search-field`, a segmented control, a form sheet for a name or a title and for Go to Note, and a text view for Write. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `.searchable`, `.alert`, `.sheet`, `TextEditor`, `Menu`, `Picker` with the segmented style, `Canvas` for the graph.
- **Autosave:** debounce 0.8 s after the last keystroke; save when leaving, when switching to Read, when changing notebook, when choosing a Library entry; pause while a conflict notice is showing; a failed save, an unresolved conflict and text being rescued from a deleted note each block leaving; typing past the limit is a failed state at once, with its message.
- **Keyboard and assistive technology (Judgement, untested):** ⌘N new note, ⌘O Go to Note, ⌘E Read and Write, Escape cancels a sheet or the switcher, Return confirms a sheet or opens the marked row, Up and Down move the marked row; arrow keys move through the Library, list and Linked from; focus goes to the first field when a sheet opens and returns to its button on close; save status, copy, delete, errors and notices are announced; a task button says `Done` or `Not done` with its words; a graph dot says how many notes link to it; each error is the field's description; Dynamic Type must be adopted and Text Size scales every size here (`TYPE-02`).
- **Editing fields:** titles and notebook names are identifiers, so no auto-capitalisation or correction (`FORM-10`); the text area offers no smart punctuation, so `[[` and `--` stay as typed.
- **Long content (decision 012):** nothing is allowed to size its parent past the screen. In a web port: `min-width: 0` on every flex or grid child that holds text, `overflow-wrap: anywhere` on prose, link labels and Write, one-line `text-overflow: ellipsis` on titles in rows, chips, tag rows and notebook names, `overflow-x: auto` on a code block or table inside its own box (with the box, not the page, scrolling), and a viewport of `width=device-width, initial-scale=1` with pinch zoom left on. A table is a run of lines that start with `|`.
- **Graph:** layout is a force layout kept inside the frame (the prototype's `graph(of:)`); labels need collision handling or a list alternative at narrow widths.
- **UIKit mapping:** `NavBar` → `UINavigationBar`; the Library → a collection list in the sidebar appearance; `Section_` and `Row` → inset-grouped cells; `IconTile` → the row's icon tile; `AlertView` → `UIAlertController`; `PullDown` → `UIMenu`; `Segmented` → `UISegmentedControl`; `Banner` → a banner with actions; `FilledStyle` → a filled `UIButton.Configuration`.

## Known limits and decisions needed

- **Delete is final:** no Recently Deleted and no Undo. The alert says what stays. A product decision.
- **Overflow is checked by image, not measured (Measured / Judgement):** the self-test asserts which blocks wrap and which scroll inside a box, that a chip is cut to its row at five widths, and that the long-content notes, notebook and search select. It cannot lay out text, so that long words wrap inside their box and that rows end in an ellipsis are seen in the long-content images only. The scroll boxes are static, clipped stand-ins in the renders; real touch scrolling and pinch zoom were not tested.
- **Title in a row is cut at the end:** a long title shows its start and an ellipsis; a title whose ending matters (a date or a number) would need a middle cut, which the prototype does not do. The whole title is in Read.
- **The graph labels collide.** On the twelve-note sample, 1 pair of labels overlaps in the 1000×660 window, 1 on iPhone and 2 at 360×420 (see Verify); link lines also pass under labels. It needs label collision handling or a list fallback, and a larger notebook will be worse. At the minimum size the 44 pt dot targets overlap as well.
- **Hit areas are wider than the visible controls** for chips, the search field, clear-search and segments (task rows are now 44 pt tall); wrapped chips' hit areas overlap by up to about 10 pt. Reviewed in code, not measured.
- **Reading marks:** bold or italic that spans a link or a tag shows its marks as text, and double-backtick inline code and `~~~` fences are not treated as code, so a link or tag inside them is still found. Not fixed in the prototype.
- **Live input, Dynamic Type, VoiceOver and real hardware keyboards were not tested.** The 0.8 s autosave and the key shortcuts are specified, not observed.
- **Conflict handling asks, it does not merge:** Keep Mine overwrites the agent's text, Use Theirs drops the person's edits, and the person cannot navigate away until they choose.
- **The reconnect refresh** (story 001) is not shown in any image.
- **Rename is a sheet, not an in-place title.** In-place editing is an open question.
- **Excerpts can repeat tags** that the row shows on its last line.
- **Dates are fixed** at 30 Nov 2026 in the prototype so renders repeat; the app uses the person's clock.
- **Text sizes:** at larger sizes the columns will need to collapse earlier.
- **Contrast of standard controls (Measured, not asserted).** Following the iPadOS look, these are left as Apple's own controls have them and are below 3:1: the selected segment's thumb against its well is **1.33:1 light, 1.91:1 dark**; a navigating chevron (label3) on a row is **1.73 / 2.41** and on the grouped ground (sidebar and phone list) **1.71 / 2.48**; the notebook card's up-down chevrons match the row figure. The self-test prints them as `MEASURED known limit` lines; they are not counted as passes or failures. The selected segment is also set semibold, and each chevron sits beside a text label, so neither carries meaning alone (**Judgement**).
- **Note tiles on the selected row (Measured, not asserted).** With the ring removed, the tile colour against the selected-row tint fill is **1.01 to 2.63 light (all ten under 3:1) and 1.05 to 3.53 dark (eight under 3:1)**; the tile's glyph still passes 3:1 on its own colour, and the row is told apart by its highlight, its title and its position, not by the tile. The self-test prints this as a `MEASURED known limit` line.
- **The content column is `min(340, max(280, w × 0.34))`** (340 at 1000 pt, the shared width), so a long meta line can still be cut with an ellipsis (single line); at 700–899 pt it is 280 to 306.

## Related

- Story: [Browse notes](../stories/001-browse-notes.md)
- Story: [Write a note](../stories/002-write-a-note.md)
- Story: [Read a note](../stories/003-read-a-note.md)
- Story: [Link notes](../stories/004-link-notes.md)
- Story: [See what links here](../stories/005-see-what-links-here.md)
- Story: [Tag notes and browse by tag](../stories/006-tag-and-browse-by-tag.md)
- Story: [Find a note](../stories/007-find-a-note.md)
- Story: [Go to a note by name](../stories/008-go-to-a-note.md)
- Story: [Open today's note](../stories/009-open-todays-note.md)
- Story: [Rename a note](../stories/010-rename-a-note.md)
- Story: [Bookmark a note](../stories/011-bookmark-a-note.md)
- Story: [Delete a note](../stories/012-delete-a-note.md)
- Story: [Manage notebooks](../stories/013-manage-notebooks.md)
- Story: [See the graph of links](../stories/014-see-the-graph.md)
- Story: [Tick tasks while reading](../stories/015-tick-tasks.md)
- Story: [Recover from a failure or an outside change](../stories/016-recover-from-a-failure.md)
- Decision: [Notes are Markdown; links and tags live in the text](../decisions/001-notes-are-markdown.md)
- Decision: [Notebooks keep notes and links apart](../decisions/002-notebooks-keep-notes-apart.md)
- Decision: [A link to a missing note is allowed and makes the note when followed](../decisions/003-a-missing-note-is-a-link-to-be-made.md)
- Decision: [Save automatically and never lose typing](../decisions/004-save-automatically.md)
- Decision: [Agents read and write notes, but do not restructure them](../decisions/005-agents-read-and-write-but-do-not-restructure.md)
- Decision: [Library, notes and note: three columns that collapse to a stack](../decisions/006-library-notes-note-three-columns.md)
- Decision: [Read and Write are two modes of one note](../decisions/007-read-and-write-are-two-modes.md)
- Decision: [Deleting a note leaves the links to it](../decisions/008-deleting-a-note-leaves-links.md)
- Decision: [Titles name notes](../decisions/009-titles-name-notes.md)
- Decision: [Today's note is named by the local date](../decisions/010-todays-note-is-named-by-the-date.md)
- Decision: [Renaming a note updates the links to it](../decisions/011-renaming-updates-links.md)
