---
type: design
---

# Projects window

Design handover for the Projects window. The working prototype is [prototype/Projects.swift](../prototype/Projects.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through the swift-prototypes `capture.sh`); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Projects --selftest`, 229 checks, all passing, plus the MEASURED known-limit lines) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; its colours are the tokens in `tokens.css`, written out in the Swift.
2. The vault's stories, decisions and index, and a brief of what today's Projects app does, supplied by the owner. The brief is background: the design is for the intended product, and differences from the shipped app are not defects. The app's source was not read to design or judge this.
3. Apple's guidance, fetched with Sosumi: [Drag and drop](https://developer.apple.com/design/human-interface-guidelines/drag-and-drop) and [Segmented controls](https://developer.apple.com/design/human-interface-guidelines/segmented-controls). The shape of the prototype (split view, rich rows, grouped forms, sheets and alerts, the page editor as a full-window cover) follows the finished [Skills window](../../../skills/requirements/designs/002-skills-window.md), which cites the HIG pages for split views, sidebars, sheets and action sheets.

Where the repo departs from Apple on purpose (the pre-Liquid Glass look, accessible red and blue), the repo wins.

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering, and any live-window input at all: no window was opened and no key or pointer event was sent. **Dragging a card between columns was not tested**: it needs a window and a pointer. The drag is designed (the lifted card, the faded origin, the outlined target column), the states are rendered from the Swift, and the live code uses SwiftUI's `onDrag` and `dropDestination`, but no drag was performed, so what a drag feels like is unknown. The live code starts a drag with `onDrag` (which records the card) and accepts it with `dropDestination`; it has no end-of-drag callback, so a drag that is cancelled may leave the origin card faded, and that was not observed either way. The prototype is a macOS app: text is the ramp's point sizes in the system font (the vos font, Inter, is not used). In `--render`, text fields, the text editor, scroll views and gestures are static stand-ins because `ImageRenderer` cannot draw AppKit controls, so images show layout, not live editing; the segmented control, pull-down menus, pickers, sheets and alerts are hand-drawn so they render. The engine's agent operations are exercised in the self-test only, with no transport. Treat this as a well-checked proposal.

## Discover

**Objective** (from the [index](../index.md)): let a person keep track of what is being done and written for each project in one place, and let agents contribute visibly without taking over.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening Projects | See their projects and what is open in each | [Browse projects](../stories/001-browse-projects.md) |
| Someone starting something | Make a project with a name and key | [Create a project](../stories/002-create-a-project.md) |
| Someone finishing something | Remove a project safely | [Delete a project](../stories/003-delete-a-project.md) |
| Someone working a project | See and move work | [See a project's board](../stories/004-see-the-board.md), [Move an issue](../stories/006-move-an-issue.md) |
| Someone who just thought of a task | Capture it in seconds | [Add an issue](../stories/005-add-an-issue.md) |
| Someone looking for one issue | Scan them all | [List all issues](../stories/007-list-all-issues.md) |
| Someone refining an issue | Change and remove it | [Edit an issue](../stories/008-edit-an-issue.md), [Delete an issue](../stories/009-delete-an-issue.md) |
| Someone who writes | Browse, read, write and tidy pages | [Browse pages](../stories/010-browse-pages.md), [Read and write a page](../stories/011-write-a-page.md), [Add a page under a page](../stories/012-add-a-page-under-a-page.md), [Delete a page](../stories/013-delete-a-page.md) |
| Someone who backs out | Not lose work by accident | [Keep or discard unsaved changes](../stories/014-keep-or-discard-changes.md) |
| Anyone hit by a failure | See why and carry on | [Recover from a failure](../stories/015-recover-from-a-failure.md) |
| Anyone with agents at work | See what they changed, safely | [See agents' changes arrive](../stories/021-keep-in-step-with-agents.md) |

**Context:** a VOS window from 360×420 up, light and dark, pointer, touch and keyboard. One person, a handful of projects, tens of issues and pages each (Judgement: no data supports these sizes; the sample data has three projects, seven issues and five pages in the largest).

**Conventions (Judgement):** iPadOS Reminders and Notes for the sidebar and list; a three-column board as in common issue trackers; grouped forms for a detail, as in Settings.

## Define

Principles (Judgement):

1. One project, three views: Board for flow, Issues for the record, Pages for writing, behind one segmented control ([decision](../decisions/004-board-issues-and-pages-are-views-of-one-project.md)).
2. Capturing is one field and one key press; everything else (type, priority, description) can wait ([story 005](../stories/005-add-an-issue.md)).
3. Anything a drag can do, a menu can do ([decision](../decisions/007-every-move-has-a-way-that-is-not-dragging.md)).
4. Writing gets a full-window editor, and nothing the person types is replaced behind their back ([decision](../decisions/008-an-agent-never-overwrites-what-is-being-edited.md)).
5. A delete says what goes with it, and an error is one sentence under the thing it is about.
6. Fewer columns at narrower widths, never fewer functions.

| Criterion | Tied to | Result |
| --- | --- | --- |
| Project order, open counts, colour rotation, empty list | Story 001 | **Measured**, 5 checks |
| Create: key suggestion (and the next free key when it is taken), upper-casing, the three messages, gating, colours never repeat, an invalid form stays open | Story 002 | **Measured**, 18 |
| Delete project cascades; the window falls back to the first project with a clean slate, also when it is deleted elsewhere | Story 003 | **Measured**, 6 |
| Board order, columns, empty column | Story 004 | **Measured**, 4 |
| Quick add: next key, defaults, blank (Return on an empty field does nothing), 200 limit, keys never reused, text returned on refusal | Story 005 | **Measured**, 8 |
| Move: status, undo, undo never overrides a newer change, same-column drop, drag state ends, stamp, every status reachable without dragging, the picker counts as a move | Story 006 | **Measured**, 9 |
| Issue list, edit (trim, revert, no-op writes nothing, limits, "updated" wording), delete, back label | Stories 007, 008, 009 | **Measured**, 12 |
| Pages: tree order and depth, snippet, new page opens editing, limits, subpages, back chain, cascade, after-delete navigation | Stories 010 to 013 | **Measured**, 23 |
| Discard asks only when changed (page and form); failure keeps text, shows its reason and clears on success | Stories 014, 015 | **Measured**, 9 |
| Agent operations and failure sentences, an exact key beating a name, ambiguity reported | Stories 016 to 020 | **Measured**, 35 (see [Agent projects](001-agent-projects.md)) |
| An agent write never overwrites an open editor; an editor cannot write into another project after its own was deleted; deletions elsewhere close the detail | Story 021 | **Measured**, 6 |
| Text at 4.5:1 on its real surface, both appearances (21 pairs each) | Accessibility NFR | **Measured**, 42 (table below) |
| Tile glyph at 3:1 on each of eight tiles, both appearances | Accessibility NFR | **Measured**, 16 |
| Row height at least 44 (project rows too, with 10 pt vertical padding), bar 50 with the title centred vertically, segmented control drawn 32, section radius 10 | Layout | **Measured from the code constants** and read from the renders; not measured on a device |
| The selected-column outline at least 3, a card told apart from its column (at least 1.1 plus a shadow) | Story 001, 004 | **Measured**, 5; the card edge is weak (1.22 light, 1.33 dark), see Known limits |
| Three board columns each at least 190 wide from 640 | Story 004 | **Judgement** (arithmetic on the layout, 584 / 3 = 195) |
| Every control reachable by keyboard; announcements; drag | Accessibility NFR, story 006 | **Not tested** |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | Sidebar plus content with the detail pushed inside; three columns (projects, view, detail) | Only the first was built. The board needs the width of the whole second column to show three readable columns; a third column would leave about 300 points for them at 980 wide (**Judgement**, arithmetic on the layout). | Two columns, the detail pushed inside ([decision](../decisions/006-two-columns-that-collapse-to-a-stack.md)) |
| Switching Board, Issues, Pages | A segmented control; a tab bar; three sidebar entries per project | A segmented control is Apple's pattern for closely related subviews of one object (read in the HIG, via Sosumi). Built and rendered. | Segmented control under the project header |
| Moving a card | Drag only; drag plus a card menu, VoiceOver actions and the Status picker | HIG asks for alternatives and undo. Menu and picker built and rendered; drag built in the live code but not run. | Both, with Undo that lasts ten seconds and never overrides a newer change ([decision](../decisions/007-every-move-has-a-way-that-is-not-dragging.md)) |
| Board at narrow width | Three squeezed columns; one column at a time with a switcher; sideways scroll with the next column peeking | The peeking scroll was built and rendered at 360 and 393. A switcher was reasoned only. | Sideways scroll below 640 content width, columns 78% wide |
| Priority marks | Colour dots; arrows and words | Colour alone fails the colour rule. Arrows with words built; High is also red (5.38 on a card in light, 4.94 in dark, **Measured**). | Icon and word on cards, icon alone in dense rows |
| Quick add | A sheet; an inline field | A field is faster for a one-line capture and matches the brief's placeholder. Inline built. | One field at the top of Board and Issues, Add appears when there is text |
| Issue detail form | One long form; a sheet | Pushed, grouped form: title, details, description, with a Status, Type, Priority pull-down each. Built. | Pushed form with pull-down pickers |
| Page editor | Inline editing in the reading view; a full-window cover | Prolonged text entry suits a full-screen cover (the styleguide's `MODAL-23`, as in the Skills window). Cover built. | Full-window cover; a new page opens in it |
| Discard and delete | One dialog; an alert for delete and an action sheet for discard | As in the Skills window. Built. | Alert for delete; for discard, an action sheet: a popover under Cancel for the page editor at regular width, and a bottom sheet in every other case, including the New Project form at every width |
| Project colour | A picker; a fixed rotation | A rotation is in the brief and keeps every tile tested. Built, with the colour shown on the form. | Rotation ([decision](../decisions/001-colour-is-assigned-not-chosen.md)) |
| Tile glyph colour | Always white; black or white by contrast | White is what iOS draws on coloured tiles and reaches 3:1 on blue (4.02), purple, pink, indigo and red; it fails on orange, green and teal, where black passes (**Measured**, 16 checks). | White when it reaches 3:1, else black (**Reviewed**: an earlier rule picked the higher contrast and put black on seven of eight) |

## The design

<img src="images/projects-board-window-light.png" width="720" alt="Projects at 980 by 640, light: the Projects sidebar with Website selected, and its Board of three columns, To Do, In Progress and Done, with cards showing key, priority, title and type">
<img src="images/projects-board-window-dark.png" width="720" alt="The same window, dark">

<img src="images/projects-issues-window-light.png" width="520" alt="The Issues tab, light: a New Issue field and a list of seven issues with type glyphs, keys, statuses and priority arrows">
<img src="images/projects-pages-window-dark.png" width="520" alt="The Pages tab, dark: a New Page field and a tree of pages with Colours and Typography indented under Design">
<img src="images/projects-issue-window-light.png" width="520" alt="An issue opened from the Board, light: the title, Status, Type and Priority rows and the description, with a Board back button and a trash button">
<img src="images/projects-page-window-dark.png" width="520" alt="A page open for reading, dark: its text, then Pages Under It with the subpages and a New Page Under It field">

<img src="images/projects-board-iphone-drag-light.png" width="260" alt="Dragging WEB-1 to In Progress, light: the card's place in To Do is faded and the In Progress column is outlined and shows the card lifted at its top">
<img src="images/projects-board-iphone-menu-light.png" width="260" alt="The card's actions menu, light: Move to To Do, In Progress and Done, and Delete Issue in red">
<img src="images/projects-board-iphone-moved-dark.png" width="260" alt="After a move, dark: Moved to In Progress with Undo at the foot">
<img src="images/projects-issue-iphone-priority-dark.png" width="360" alt="The Priority pull-down open, dark, with High checked">
<img src="images/projects-sidebar-iphone-new-error-light.png" width="360" alt="New Project sheet, light: the key WEB is red and one sentence under the form says Another project has the key WEB">
<img src="images/projects-page-iphone-discard-light.png" width="360" alt="Discard Changes popover under Cancel in the page editor, light">

<img src="images/projects-board-ipad-11-light.png" width="260" alt="iPad 11 inch portrait, light: the project list is behind a button; the Board takes the width">
<img src="images/projects-overlay-ipad-11-dark.png" width="260" alt="The same size with the Projects list shown over the Board, dark">
<img src="images/projects-sidebar-iphone-light.png" width="200" alt="iPhone: the Projects list as the first screen of a stack, with a count and a chevron on each row">
<img src="images/projects-board-iphone-light.png" width="200" alt="iPhone: the Board, with To Do filling the width and In Progress peeking at the edge">
<img src="images/projects-pages-iphone-dark.png" width="200" alt="iPhone: the Pages tab, dark, with indented subpages">
<img src="images/projects-sidebar-iphone-empty-dark.png" width="200" alt="iPhone: No Projects, dark, with a New Project button">

<img src="images/projects-board-iphone-longcontent-light.png" width="260" alt="Long content on a phone, light: a 60-character project name cut with an ellipsis in the header, and Board cards whose long titles wrap for up to three lines and end in an ellipsis; the next column peeks at the edge">
<img src="images/projects-page-iphone-longcontent-light.png" width="260" alt="A page with long content on a phone, light, on the white ground: a five-line title, an unbroken word wrapped inside its lines, a long address wrapped, a code block that scrolls inside its own box with its indicator, and Pages Under It as a grey card with a long subpage title cut in the middle">
<img src="images/projects-issue-iphone-longcontent-light.png" width="260" alt="An issue with long content on a phone, light: the title wrapped in full in a grey card, Details as a grey card, and the description as wrapped text directly on the white ground">
<img src="images/projects-issue-min-longdelete-light.png" width="360" alt="Delete issue at 360 by 420, light: the question cut in the middle after three lines so the alert stays on the screen">
<img src="images/projects-page-window-longedit-light.png" width="520" alt="The page editor at 980 by 640, light, with the long page: the title and the text wrap in full, nothing scrolls sideways">

More states, each in light and dark (replace `light` with `dark`): [board in landscape](images/projects-board-iphone-landscape-light.png), [board on iPad mini](images/projects-board-ipad-mini-light.png), [board on iPad 13 inch](images/projects-board-ipad-13-light.png), [minimum 360×420](images/projects-board-min-light.png), [refused quick add](images/projects-board-iphone-add-error-light.png), [error banner](images/projects-board-iphone-banner-light.png), [no issues](images/projects-issues-iphone-empty-light.png), [no pages](images/projects-pages-iphone-empty-light.png), [status picker](images/projects-issue-iphone-status-light.png), [delete issue](images/projects-issue-iphone-delete-light.png), [subpage](images/projects-page-iphone-subpage-light.png), [page menu](images/projects-page-iphone-menu-light.png), [delete page with subpages](images/projects-page-iphone-delete-light.png), [new page in the editor](images/projects-page-iphone-new-light.png), [editor with changes](images/projects-page-iphone-edit-light.png), [editor: an agent changed the page](images/projects-page-iphone-stale-light.png), [discard in the editor, compact](images/projects-page-iphone-discard-light.png), [new project](images/projects-sidebar-iphone-new-light.png), [new project, a good one](images/projects-sidebar-iphone-new-ok-light.png), [new project, name too long](images/projects-sidebar-iphone-new-name-error-light.png), [new project discard](images/projects-sidebar-iphone-newdiscard-light.png), [project menu](images/projects-sidebar-iphone-menu-light.png), [delete project](images/projects-sidebar-iphone-delete-light.png), [projects did not load](images/projects-sidebar-iphone-loadfail-light.png), [minimum editor](images/projects-page-min-edit-light.png), [minimum new project](images/projects-sidebar-min-new-light.png).

**Long content** (`--keys longcontent`, then `longissue`, `longpage` or `longedit`; the iPhone ones also in dark by replacing `light` with `dark`): [Board, iPhone](images/projects-board-iphone-longcontent-light.png); [Board, minimum](images/projects-board-min-longcontent-light.png); [Board, window](images/projects-board-window-longcontent-light.png); [Issues, iPhone](images/projects-issues-iphone-longcontent-light.png); [Issues, minimum](images/projects-issues-min-longcontent-light.png); [Issues, window](images/projects-issues-window-longcontent-light.png); [Pages, iPhone](images/projects-pages-iphone-longcontent-light.png); [Pages, minimum](images/projects-pages-min-longcontent-light.png); [Pages, window](images/projects-pages-window-longcontent-light.png); [Issue, iPhone](images/projects-issue-iphone-longcontent-light.png); [Issue, minimum](images/projects-issue-min-longcontent-light.png); [Issue, window](images/projects-issue-window-longcontent-light.png); [Delete issue, iPhone](images/projects-issue-iphone-longdelete-light.png); [Delete issue, window](images/projects-issue-window-longdelete-light.png); [Page, iPhone](images/projects-page-iphone-longcontent-light.png); [Page, minimum](images/projects-page-min-longcontent-light.png); [Page, window](images/projects-page-window-longcontent-light.png); [Page editor, iPhone](images/projects-page-iphone-longedit-light.png); [Page editor, minimum](images/projects-page-min-longedit-light.png).

**Screens.**

- **Projects** (sidebar): Large Title, a count, rich rows on one inset-grouped card: coloured tile, name, key, open count; the open project a tint-filled row (the tile has no outline; see Known limits). Add (`plus`) trails in the bar.
- **Project**: a 44 pt tile (radius 10), the name, a key chip and "5 open · 2 done"; the Board, Issues, Pages control; a banner slot; then the view. More (`ellipsis.circle`) holds Delete Project.
- **Board**: a New Issue field, then three columns, each a Headline with a status glyph, a count and cards. A card is key, priority, title (up to three lines), and type.
- **Issues**: a New Issue field, a count ("7 issues, oldest first"), rows with a type glyph, title, key, status and a priority arrow.
- **Pages**: a New Page field, a count, a tree of rows (page glyph, title, "In Parent › Child" for a subpage, the first line, "Updated … · 2 subpages").
- **Issue**: on the white ground: the key in the bar with a back button naming where it came from and a trash button; Title and Details (three pull-downs) as grey cards; Description as text directly on the white ground; "Updated 12 minutes ago."
- **Page**: on the white ground: Edit and More in the bar; the title and when it changed; the text, whose code blocks scroll inside their own box; "Pages Under It" as a grey card with the subpages and a field to add one.
- **Editor**: Cancel, "Edit Page" or "New Page", Save; the title; the text; a footer with the count that becomes the reason Save is unavailable.
- **Sheet, alerts, action sheet, menus**: New Project as a sheet; delete as alerts; discard as an action sheet; the project, page and card menus and the three pickers as pull-downs.

**Sizes (shared component spec, rules LAYOUT-03/04/10, CTRL-05, A11Y-01/02, TYPE-04/21, MODAL-09, NAV-10):** rows 44 minimum, 16 pt insets, 10 pt vertical padding and a 2 pt line gap; the segmented control is drawn 32 (28 segments in a 2 pt well, thumb radius 6, labels 13) with a 44 pt hit area added vertically only, 8 pt under the header; icon tiles 29 (radius 6), 44 (10) and 56 (12); key chip 13 mono with 4 pt vertical padding; priority, status and type glyphs 13; pop-up chevrons 13; undo bar 44; pull-down and picker menus 250 wide with 16 pt row insets; alert 270 wide; page and issue markdown H1 22 bold, editor and page titles 28 bold in a 44 pt row; form label column 96; search field (kit part, not used by a Projects screen) 36 drawn with a 44 hit area and a 44 clear button.

**Long content (decision 011) and the ground (decision 012).** No screen is ever wider than the window. Prose wraps anywhere; a project name is cut after one line in its row and header; a page row's title after one line; an issue row's after two; a Board card's after three; a long title in a delete alert is cut in the middle after three lines. A code block scrolls inside its own box (rendered clipped at its edge with an indicator whose length is the share of the line that shows; the live window uses a horizontal ScrollView). The editor wraps every line. The issue and page panes sit on the primary ground, with the secondary grey for the cards in them; the Board, lists and Projects list stay on the grouped grey. **Measured** by the self-test: the fixture is inside every limit, prose and bullets wrap, a code block is `scrollInside`, the code line is wider than a phone's measure, and the line limits above are the ones the screens use. **Not measured:** how the platform wraps a word inside a box (visible in the images, not testable without a layout pass) and the live horizontal scroll (no window).

**Never changes:** a 50 pt bar with plain tint bar items, Cancel leading and the confirming action trailing in sheets and the editor, 44 pt rows with 16 pt insets, one-sentence errors as a footer or banner, destructive items red and last.

**Flexes:** the sidebar column is `min(280, max(200, width x 0.286))` from 900 (280 from 980; the overlay at 700 to 899 is 280); at 700 to 899 it hides behind a `sidebar.leading` button and opens over the content with a dim; below 700 the screens stack with back buttons ("‹ Projects", "‹ Board", "‹ Issues", "‹ Pages", "‹ Design"), falling back to "Back" when the title would not fit. The Board is three equal columns from 640 points of content width, and below that scrolls sideways with columns 78% wide so the next one peeks. Resizing across a threshold changes the arrangement, not the state: the open project, tab and detail are kept (**Judgement**: the state lives in the model, not in the layout, and no resize was observed because there is no live window).

**Colours** (**Measured**, composited over the real surface):

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on grouped / on row | 18.82 / 21.00 | 17.01 / 13.94 |
| Secondary label on grouped / on row | 4.85 / 5.16 | 5.95 / 5.27 |
| Secondary label on a board column / on a card | 4.60 / 5.16 | 6.19 / 5.27 |
| Tint text on grouped / on row / on a board column / on a card | 4.99 / 5.57 / 4.56 / 5.57 | 6.01 / 4.92 / 6.52 / 4.92 |
| Red text (High, errors) on grouped / on a card | 4.83 / 5.38 | 6.03 / 4.94 |
| A card against its column (an edge, not text) | 1.22 | 1.33 |
| White on the selected-row tint fill | 5.57 | 5.31 |
| Label on a key chip | 16.44 | 12.84 |
| Tile glyph on each of eight tiles (white where it reaches 3:1, else black) | all at least 3 | all at least 3 |
| Selected-column outline (tint) on a board column | at least 3 | at least 3 |

| State | Why |
| --- | --- |
| Projects, empty | One empty state in the sidebar, with New Project; the content column stays blank rather than repeat it |
| Projects, load failed | A reason and Try Again, because a host that did not answer is not something the person can fix |
| Board | Cards by priority; Add appears with typed text |
| Dragging | The origin fades, the target column outlines in tint and shows the lifted card; a column that cannot take it shows nothing |
| Card menu | Move to each status, Delete Issue last and red |
| Moved | A confirmation with Undo at the foot, announced |
| Refused add | The typed text stays; one sentence under the field |
| Banner | A red triangle and the reason, above the view, cleared on the next success |
| Issue, picker open | The pull-down shows the choices with the current one checked |
| Page, new | Opens in the editor; Save is unavailable until the page differs |
| Editor, an agent changed the page | A banner above the title; the person's text stays; Save replaces the agent's version |
| Discard | Action sheet: Discard Changes; Keep Editing; Escape or an outside click means keep editing |
| Delete | Alert: Cancel leading, Delete trailing and red, with the sentence about what goes too |
| New Project | The assigned colour is shown; the footer is a hint, or the first problem |

## Verify

**Self-test (Measured):** 229 checks pass (197 before the long-content pass, which added 14 overflow checks and 18 contrast pairs on the new grounds; the two Blue-tile edge checks had been removed with the ring earlier). Contrast pairs that the standard controls leave below their bar are printed as `MEASURED known-limit` lines, not asserted and not failed. They cover every story's criteria in the engine and the window's state, the agent operations and their failure sentences, and the contrast of text and tile glyphs in both appearances. Defects found while building and fixed: a self-test expectation that a two-letter word gives no key was wrong (it is a valid key); the Board's narrow layout rendered off-centre; the pull-downs were clipped by the card they sat in; the page list showed raw `**` marks in its first line. The independent review (below) then found, and the self-test now guards against, an editor writing into another project's page after its own project was deleted, stale typed text and undo surviving a project switch, Undo overriding a newer agent change, an exact key losing to a name, an ambiguous `under`, and a suggested key already in use.

**Live input:** not driven, and no window was opened. Shortcuts exist in the code (Escape, Return, ⌘N, ⌘E, ⌘S) and were not exercised. Dragging was not tested.

**Layout (Measured by image):** window 980×640, iPhone 393×852, landscape 852×393, iPad mini 744×1133, iPad 11" 834×1194, iPad 13" 1032×1376 (Board), and the minimum 360×420, light and dark, with menus, pickers, sheets and alerts rendered over the screen they belong to. The compact New Project sheets are the exception: they are rendered over the project screen, which has no Add button at that width (the button is on the Projects list). Landscape at 393 high shows only the project header and the top of the board; below 520 points high the header is compacted (a 28 pt tile and one-line name).

## External review

One independent read-only reviewer (Opus) was used, as instructed, and was told not to read the shipped app. It re-ran the self-test, re-rendered 37 linked images (all byte-identical to the vault's, so they come from the current Swift) and added probes to a scratch copy. Its findings and what was done:

| Finding | Disposition |
| --- | --- |
| A project deleted elsewhere while one of its pages was open in the editor let Save write into the same-numbered page of the next project (data loss) | Fixed: a draft carries its project's key, Save refuses and says so; tested |
| After a project is deleted or vanishes, half-typed quick-add text, the Pages tab and the undo bar survived into the next project | Fixed: both paths go through the same fallback as choosing a project; tested |
| Undo overrode a newer change (an agent's Done reverted to To Do) | Fixed: Undo applies only while the card is where the move put it; tested |
| A project named WEB beside the project keyed WEB could never be reached by an agent | Fixed: an exact key beats a name; tested |
| `write_page`'s `under` took the first of two pages with one title | Fixed: reported, never guessed; tested |
| Live drag could not produce the designed states (nothing recorded which card was dragged) | Fixed in code (`onDrag` records the card); the live drag is still not run. A missing end-of-drag callback is a limit |
| Undo bar: timer started on appear, a second move was not announced and the first timer removed it; six seconds was short | Fixed: one timer per move, announced each time, ten seconds. No ⌘Z yet (open) |
| A refused subpage add showed no reason; a refused page add showed it below the list | Fixed: shown under the field in both; tested for the subpage |
| The Status picker gave no Undo or announcement though story 006 counts it as a move | Fixed: it calls the same move; tested |
| In dark, cards and their columns were about 1.0:1 | Fixed: the column is darker than the page in dark; the edge is now 1.33 (dark) and 1.22 (light), which is still weak and is left to the shadow (limit below) |
| Tile glyph rule put black on seven of eight tiles | Fixed: white when it reaches 3:1, else black |
| At 360×420 the header, tabs and field took about 170 of 420 points | Corrected: the header compacts below 520 points high (a little saved); still tall (limit below) |
| New Project discard popover sat at the window's top-left | Fixed: that form uses the bottom action sheet at every width |
| The rendered card menu offered Move to the card's own status | Fixed: the current status is left out in the menu and in the live context menu. The trigger (a long press) is still not drawn in a still image |
| Suggested key can already be taken ("Webshop" suggests WEB) | Fixed: the next free key (WEB2); tested |
| Return on an empty field showed "An issue needs a title." | Fixed: it does nothing; tested |
| Handover: three failure sentences were checked only as non-empty; some Measured checks tested nothing (a count of statuses, a form compared with itself, fixed arithmetic, a Board back label contradicting story 010); rows did not add up; "4.83 on the card" and "lowest pairing 4.60" were wrong; the compact-sheet claim was overstated | Corrected: exact sentences are checked, weak checks replaced or removed (the column arithmetic is now labelled Judgement), the rows now add up to 199, the numbers were corrected and the claim reworded |
| Open questions missing: agent provenance, Undo's lifetime, whether a picker change is a move, key against name, `under` with two titles, an editor whose project is deleted, a suggested key in use, the tile glyph rule | Added to the index (the last five are resolved as written in the design but are product choices) |
| Hand-drawn dialogs, pickers and menus instead of platform controls | Accepted for the prototype (`ImageRenderer`); required at the port |
| Consistency pass against the cross-app component spec: the segmented control drew 40 with a 40 hit area, project rows 52, bar title 3 pt high, 22 pt editor title, 11 and 12 pt glyphs, 280 alert, 230 picker, a white tile ring added for contrast | Applied (see Sizes under Screens): segmented 32 with a 44 hit area, rows 44, bar content centred in 50, glyphs 13, editor title 28, alert 270, picker 250, tile radius tokens, no tile ring; self-test 197 checks pass; all 156 images re-rendered from the changed Swift. The standard-look contrast figures are now Known limits, MEASURED not asserted |
| Long content and the ground (the Skills page, built on a phone, let one long word make its column far wider than the screen; the Notebooks note and the Skills body were then put on white): this design had no rule for content wider than the screen, and its page and issue panes were on the grouped grey | Applied: decision 011 (the overflow rule) and decision 012 (the ground), a verifiable NFR and a criterion on ten stories, a long-content state (`--keys longcontent`) with 28 new images at 393, 360 and 980 wide, code blocks that scroll inside their own box, line limits taken from one rule, the issue and page panes on the primary ground with grey cards and the description unframed; 32 existing images re-rendered; self-test 229 checks |

Dispositions were verified by re-running the self-test (199 checks pass) and re-rendering every image after the fixes.

## Handoff specs

- **Layout:** a split view with `sidebar` and `content` slots; one column below 700; the project list behind a button at 700 to 899. The Board is a three-column grid from 640 points of content width, and a horizontal scroller below.
- **Platform controls to use:** a sidebar list and inset-grouped lists, rows with an icon tile, a segmented control, grouped sections with an error footer, an empty state, a banner, an alert, an action sheet, pull-down menus for the pickers and for the project and page actions, a context menu on cards, a form sheet for New Project, and a full-window cover for the editor. In SwiftUI terms: `NavigationSplitView`, `List`, `Picker(.segmented)`, `Menu`, `.contextMenu`, `.alert`, `.confirmationDialog`, `.draggable` (with an end-of-drag signal) and `.dropDestination`, `.fullScreenCover`, `.sheet`.
- **Keyboard and assistive technology (Judgement, untested):** Return in a New field adds; Escape cancels and means Keep Editing in the discard popover; ⌘S saves; ⌘N adds a project; ⌘E edits. Each card is one element reading key, title, priority, type and status, with VoiceOver actions Move to To Do, In Progress and Done. Moves, saves, deletes and errors are announced; each error is its field's description. Focus goes to the first field when a sheet or the editor opens and returns to its button when it closes.
- **Drag:** begin after about three points; the drag image is the card, translucent; the target column outlines while the card is over it; dropping elsewhere returns the card. Drag is not tested and its feel is a decision for the port.
- **Editing fields:** keys are identifiers, so no auto-capitalisation beyond upper-casing and no correction; titles allow correction.
- **UIKit mapping:** `NavBar` → `UINavigationBar`; the Projects list → a collection list in the sidebar appearance; `Section_` and `Row` → inset-grouped cells; `ProjectTile` → the row's icon tile; `BoardColumn` and `IssueCard` → a compositional-layout collection with drag and drop delegates; `PullDown` and `PickerMenu` → `UIMenu`; `ActionSheet` and `AlertView` → `UIAlertController`; `Segmented` → `UISegmentedControl`.

## Known limits and decisions needed

- **Drag was not tested.** See above; only its rendered states and the engine's `move` are checked.
- **Selected-row tiles (standard look, no outline).** On a selected row the tile sits on the tint fill and has no ring any more (it was a contrast-only addition). MEASURED, not asserted: tile against the selected-row fill in light is Blue 1.39, Purple 1.35, Orange 2.53, Green 2.51, Pink 1.53, Teal 2.16, Indigo 1.01, Red 1.57, and in dark 1.46, 1.51, 2.58, 2.63, 1.51, 2.67, 1.05, 1.56. Indigo and Blue nearly disappear into the fill. The tile is decoration and the row's text carries the meaning.
- **Segmented control (standard look, no outline).** The thumb against the well is 1.33:1 in light and 1.91:1 in dark (MEASURED, not asserted), as Apple's own control has it; the thumb colour and shadow tell the segments apart.
- **Minimum size.** At 360×420 the bar, compacted header, tabs and New Issue field take about 210 of 420 points (read from the render) before the first card; at 852×393 they take more than half. A header that scrolls away was not designed.
- **Card edge.** A card is told apart from its column by a 1.22 (light) or 1.33 (dark) fill difference and a faint shadow; neither is a strong edge.
- **Drag wiring.** The live drag code records the dragged card at drag start and clears it on drop or leave; it has no end-of-drag callback, so a cancelled drag may leave the origin faded. Not run.
- **Undo.** Undo lasts ten seconds, has no ⌘Z, and is dropped on any project switch; whether it should be longer or a stack is open.
- **Agent provenance.** Nothing marks an issue or page as made or changed by an agent; the objective says agents contribute visibly, but the design shows no badge.
- **Landscape.** At 852×393 the project header, tabs and quick add take about 230 of 393 points before any card shows; a compact header at short heights is not designed.
- **No project settings.** A project cannot be renamed, re-keyed or recoloured, and an issue cannot move between projects (open questions on the index).
- **Ordering.** Within a column cards run by priority then creation; there is no manual order, so dragging within a column does nothing.
- **Markdown.** Pages are rendered through a small Markdown subset (headings, lists, code, bold) as an assumption; the product has not said whether pages are Markdown. The subset has no tables, so a table typed in a page shows as text and wraps; if tables are added they scroll inside their box like code.
- **Long content is shown by static stand-ins.** `ImageRenderer` cannot draw a scroll view, so a code block in the images is clipped at its box edge with an indicator, and the live horizontal scroll was never run. How the platform wraps a word inside a box is visible in the images and not measured. The page title wraps in full at 28 points, so a 120-character title takes five lines on a phone (the design shows it whole because it is the thing being read; a cut title there is an open choice).
- **An issue's description has no card.** On the white ground it is text under its header; whether an empty description should show a field outline so it reads as editable is open (the placeholder "Add a description" is the only cue).
- **Deletes cascade after one confirmation**, with no undo. A trash is an open question.
- **A drag started before an agent moved the same card** has no designed outcome beyond last write wins.
- **Text sizes:** Dynamic Type was not tested; at larger sizes the Board will need to scroll sideways earlier.
- **Hand-drawn controls** (segmented control, pull-downs, pickers, alerts, sheets) stand in for platform ones because `ImageRenderer` cannot draw them; the port must use the real controls.

## Related

- Story: [Browse projects](../stories/001-browse-projects.md)
- Story: [Create a project](../stories/002-create-a-project.md)
- Story: [Delete a project](../stories/003-delete-a-project.md)
- Story: [See a project's board](../stories/004-see-the-board.md)
- Story: [Add an issue](../stories/005-add-an-issue.md)
- Story: [Move an issue between columns](../stories/006-move-an-issue.md)
- Story: [List all issues](../stories/007-list-all-issues.md)
- Story: [Edit an issue](../stories/008-edit-an-issue.md)
- Story: [Delete an issue](../stories/009-delete-an-issue.md)
- Story: [Browse a project's pages](../stories/010-browse-pages.md)
- Story: [Read and write a page](../stories/011-write-a-page.md)
- Story: [Add a page under a page](../stories/012-add-a-page-under-a-page.md)
- Story: [Delete a page](../stories/013-delete-a-page.md)
- Story: [Keep or discard unsaved changes](../stories/014-keep-or-discard-changes.md)
- Story: [Recover from a failure](../stories/015-recover-from-a-failure.md)
- Story: [See agents' changes arrive](../stories/021-keep-in-step-with-agents.md)
- Decision: [Colour is assigned, not chosen](../decisions/001-colour-is-assigned-not-chosen.md)
- Decision: [Issue keys are permanent and never reused](../decisions/002-issue-keys-are-permanent-and-never-reused.md)
- Decision: [Board, Issues and Pages are views of one project](../decisions/004-board-issues-and-pages-are-views-of-one-project.md)
- Decision: [Pages are a tree, and a new page opens for writing](../decisions/005-pages-are-a-tree-and-a-new-page-opens-for-writing.md)
- Decision: [Projects and project: two columns that collapse to a stack](../decisions/006-two-columns-that-collapse-to-a-stack.md)
- Decision: [Every move has a way that is not dragging](../decisions/007-every-move-has-a-way-that-is-not-dragging.md)
- Decision: [An agent never overwrites what is being edited](../decisions/008-an-agent-never-overwrites-what-is-being-edited.md)
- Decision: [Deleting says what goes with it](../decisions/009-deleting-says-what-goes-with-it.md)
- Decision: [Limits apply the same to everyone](../decisions/010-limits-apply-the-same-to-everyone.md)
- Decision: [Long content stays inside its box](../decisions/011-long-content-stays-inside-its-box.md)
- Decision: [Long-form text sits on white, the cards beside it](../decisions/012-long-form-text-sits-on-white.md)
