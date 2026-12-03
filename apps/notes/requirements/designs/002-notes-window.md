---
type: design
---

# Notes window

Design handover for the Notes window. The working prototype is [prototype/Notes.swift](../prototype/Notes.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through `scripts/capture.sh`); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Notes --selftest`, 143 checks, all passing) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; rule IDs are cited as `NAV-05`, `LIST-03`…. Its colours are the tokens in `tokens.css`, written out in the Swift.
2. The stories, decisions and index in this vault, which came from the owner's brief and one read of the current app (no code, tests or documents of the app were used for the design).
3. Apple's guidance, fetched with Sosumi: [Lists and tables](https://developer.apple.com/design/human-interface-guidelines/lists-and-tables) (persistent selection highlight in a hierarchy, a disclosure indicator to drill in, succinct row text), [Text views](https://developer.apple.com/design/human-interface-guidelines/text-views) (long editable text, leading aligned, system label colour), and the guidance already applied in the [Skills window](../../../skills/requirements/designs/002-skills-window.md) for [split views](https://developer.apple.com/design/human-interface-guidelines/split-views) and [sheets](https://developer.apple.com/design/human-interface-guidelines/sheets).
4. iPadOS Notes, from the designer's knowledge of it (**Judgement**); no screenshots of it were used.

Where the repo departs from Apple on purpose (the pre-Liquid Glass look, accessible red and blue), the repo wins.

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering, and **live-window input of any kind** (no window was opened and no key event was sent; other work shared the screen). The prototype is a macOS app: text is set at the ramp's point sizes in the system font (the vos font, Inter, is not used). In `--render`, the text area, text fields and scroll views are static stand-ins because `ImageRenderer` cannot draw AppKit controls, so images show layout, not live typing; menus, the alert and the sheet are hand-drawn so they render. The clock is fixed at Tuesday 9 June 2026, 10:30. Treat this as a well-checked proposal.

The design was made from the vault and the styleguide, not from the shipped app.

## Discover

**Objective** (from the [index](../index.md)): let a person capture a thought in seconds and trust it is kept.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening Notes | See recent notes, tell them apart without opening them | [Browse notes](../stories/001-browse-notes.md) |
| Someone with something to write | Start and type, with no saving step | [Write a note](../stories/002-write-a-note.md) |
| Someone who half remembers | Search every folder | [Find a note](../stories/003-find-a-note.md) |
| Someone with a few key notes | Keep them on top | [Pin a note](../stories/004-pin-a-note.md) |
| Someone tidying | Add and delete folders, move notes | [Add and delete folders](../stories/005-organise-in-folders.md), [Move a note](../stories/006-move-a-note.md) |
| Someone who slips | Delete without fear, recover, or delete for good | [Delete and recover](../stories/007-delete-and-recover.md), [Delete forever](../stories/008-delete-forever.md) |
| Anyone hit by a failure | Keep what they typed | [Recover from a failure](../stories/009-recover-from-a-failure.md) |
| Someone whose agent writes notes | See them appear | [See what agents change](../stories/010-follow-agent-changes.md) |

**Context:** a VOS window from 360×420 up, light and dark, pointer, touch and keyboard. The agent operations have no screen; their proposal is [Agent notes](001-agent-notes.md).

## Define

Principles (Judgement):

1. Writing is the point: a new note is one tap, there is no save step, and the text fills the window ([decision](../decisions/002-save-as-you-type.md)).
2. The list has to be scannable: title, time and preview on every row, grouped by when ([decision](../decisions/003-the-first-line-is-the-title.md)).
3. Never lose writing: deletion waits 30 days, failures keep the text ([decision](../decisions/004-keep-deleted-notes-for-30-days.md)).
4. A recoverable action asks nothing; a final one asks once.
5. An error is one sentence next to what it is about.
6. Fewer panes at narrower widths, never fewer functions (`LAYOUT-11`) ([decision](../decisions/007-three-columns-that-collapse-to-a-stack.md)).

| Criterion | Tied to | Result |
| --- | --- | --- |
| Browse: titles, previews, group headings and boundaries, times, counts | Story 001 | **Measured**, 19 checks |
| Write: new note placement, save rules, edited time, cap, blank notes | Story 002 | **Measured**, 15 |
| Search across folders, deleted excluded, cleared by place or new note | Story 003 | **Measured**, 10 |
| Pin and unpin; deleting unpins | Story 004 | **Measured**, 4 |
| Folders: names, limits, delete, fall back, recover into the first | Story 005 | **Measured**, 14 |
| Move keeps the note open, not the edited time | Story 006 | **Measured**, 4 |
| Delete, recover, read-only, 30-day sweep boundary, blank note | Story 007 | **Measured**, 9 |
| Delete forever only on deleted notes | Story 008 | **Measured**, 2 |
| A reload keeps the typed draft; agent changes appear | Story 010 | **Measured**, 1 (the 5 second delivery is a host matter and **not tested**) |
| Failed save keeps text and refuses to leave; load failure state | Story 009 | **Measured**, 8 |
| Agent list, read, create, append: results, errors and limits | Stories 011 to 014 | **Measured**, 25 |
| Text ≥ 4.5:1 on its real surface, both appearances | `COLOR-14`, accessibility NFR | **Measured**, 32 (table below) |
| Row height ≥ 44, inset 16, bar 50, section radius 10 | `LAYOUT-03/04/14` | **Measured by image** |
| Long content never widens the page down to 360: note text wraps, row and folder names cut, search and name fields one line | Index NFR "No sideways overflow"; stories 001, 002, 003, 005 | **Measured by image** (13 images, 3 sizes); engine rules **Measured**, 9 checks; real touch scrolling and pinch zoom **not tested** |
| Every control reachable by keyboard; announcements; autosave timing | Accessibility NFR, story 002 | **Not tested** |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | Folders, notes and note as three columns; a list with a drawer | The Skills window uses the same three tiers and its collapse rules were reviewed there. iPadOS Notes does the same (Judgement). | Three columns collapsing to a stack |
| Where Save lives | A Save button and discard warning; saving as you type | The stories settle it ([decision](../decisions/002-save-as-you-type.md)). The design shows nothing to press, and spends its one control on failure: a banner and Try Saving Again. | No Save control |
| The note's title | A title field; the first line | The first line ([decision](../decisions/003-the-first-line-is-the-title.md)). The detail shows the text only, so the title is not repeated. | Title is the first line, shown bold in the list only |
| The list row | One line; title, time and preview, with the folder in All Notes and search | Three lines tell notes apart without opening them (**Judgement**); the folder line appears only where a row could be in any folder. | Rich row (`LIST-03`) |
| Grouping | A flat list; date headings with Pinned first | Date headings are in the story. Headings are Headline text above separate inset cards, as on iPadOS. | Grouped cards |
| Folders column | All Notes, folders and Recently Deleted as one list; headers between | One list with spacing keeps the Large Title "Folders" from being repeated by a header. | One list, gaps between the three kinds |
| New Folder | Inline field in the sidebar; a sheet | A sheet gives room for the one-sentence error and a gated Add (`FORM-16`, `MODAL-18`). The entry point is a button pinned at the foot of the sidebar. | Form sheet |
| Delete folder | In the sidebar; a menu in the list bar; a bar button | A one-item menu is not a menu (`CTRL-18`); a folder's actions belong to the list that shows it, and the first folder offers none. | A trash button in the list bar |
| Move | A sheet; a pull-down menu | One choice among few folders: a pull-down with a tick on the current folder. | Pull-down under the Folders button |
| Delete confirmations | Alert for folder and for forever; none for a note | A recoverable delete needs no alert (`MODAL-12`); it shows Note deleted with Undo (`FEED-19`). The folder alert says how many notes with text go to Recently Deleted. | Alerts only where final or large; Undo after the rest |
| Narrow widths | Always three columns; hide the folders; stack | Same three bands as Skills. | Three columns at ≥900, Folders behind a button 700 to 899, stack below 700 |
| Glyph colour | Folder colours as Apple uses; tint | Yellow on white fails 3:1; the tint passes ([contrast](#contrast-measured)). | Tint |

## The design

<img src="images/notes-window-light.png" width="720" alt="Notes at 980 by 640, light: the Folders sidebar with All Notes selected, the list grouped under Pinned, Today and Yesterday with rich rows, and the Groceries note open on the right">
<img src="images/notes-window-dark.png" width="720" alt="The same window, dark">

<img src="images/notes-folder-window-light.png" width="520" alt="The Work folder open: only its notes are listed and the More button sits beside compose">
<img src="images/notes-search-window-dark.png" width="520" alt="A search for sourdough, dark: matches from every folder, each row naming its folder">
<img src="images/notes-deleted-window-light.png" width="520" alt="Recently Deleted: a deleted note is read-only with Recover and Delete in the bar and the dates it was deleted and edited">

<img src="images/notes-move-window-light.png" width="360" alt="The Folders pull-down under its button: Notes ticked, Work and Recipes">
<img src="images/notes-failed-window-light.png" width="360" alt="A failed save, light: one banner says the text is still here and holds Try Saving Again; the typed line is kept">
<img src="images/notes-toast-window-light.png" width="360" alt="After deleting a note: Note deleted with Undo at the foot of the window, and No Note Selected on the right">
<img src="images/notes-deletefolder-window-light.png" width="360" alt="Delete Work alert: its 2 notes go to Recently Deleted for 30 days; Cancel leads, Delete is red and trails">
<img src="images/notes-newfolder-error-window-light.png" width="360" alt="New Folder sheet with a name that already exists: the name is red and one sentence under it names the clash; Add is dimmed">
<img src="images/notes-forever-window-dark.png" width="360" alt="Delete This Note Forever alert, dark">

<img src="images/notes-ipad-11-light.png" width="260" alt="iPad 11 inch portrait, light: folders hidden behind a button; the list and the note share the width">
<img src="images/notes-overlay-ipad-11-dark.png" width="260" alt="The same size with the folders shown over the list, dark">
<img src="images/notes-iphone-sidebar-light.png" width="200" alt="iPhone: Folders as the first screen of a stack">
<img src="images/notes-iphone-list-light.png" width="200" alt="iPhone: the list with chevrons and a back button to Folders">
<img src="images/notes-iphone-light.png" width="200" alt="iPhone: the Groceries note with the Edited line and its toolbar">
<img src="images/notes-iphone-empty-dark.png" width="200" alt="iPhone: no notes, dark, with a New Note button">

More states, each in light and dark (replace `light` with `dark`): [no notes](images/notes-empty-window-light.png), [no results](images/notes-iphone-search-none-light.png), [load failed](images/notes-iphone-loadfail-light.png), [a new blank note](images/notes-newnote-window-light.png), [folders and notes failed to load](images/notes-loadfail-window-light.png), [search results in the stack](images/notes-min-search-light.png), [landscape](images/notes-iphone-landscape-light.png), [minimum 360×420](images/notes-min-light.png), [minimum, failed save](images/notes-min-failed-light.png), [minimum, delete forever](images/notes-min-forever-light.png).

### Long content

The rules are in [Long content stays inside its box](../decisions/010-long-content-stays-inside-its-box.md); `--keys longcontent` adds a folder with a 60-character name and a note whose 137-character first line, 140-character link and 80-character token have no space to break at.

<img src="images/notes-window-longcontent-light.png" width="520" alt="Notes at 980 by 640 with long content, light: a folder with a 60-character name is cut to Quarterly-planning… in the sidebar and in the rows; the long note's title and link are single cut lines in the list, and the note on the right shows the whole first line, link and token wrapped inside the column">
<img src="images/notes-window-longcontent-dark.png" width="520" alt="The same window, dark">

<img src="images/notes-iphone-longcontent-light.png" width="200" alt="iPhone: the long note, with its first line, link and token wrapping within the screen">
<img src="images/notes-iphone-longcontent-dark.png" width="200" alt="The same note, dark">
<img src="images/notes-iphone-longcontent-list-light.png" width="200" alt="iPhone: the list with the long note's title, preview and folder each cut with an ellipsis on one line">
<img src="images/notes-iphone-longcontent-sidebar-light.png" width="200" alt="iPhone: the Folders screen with the long folder name cut with an ellipsis">
<img src="images/notes-iphone-longcontent-menu-light.png" width="200" alt="iPhone: the Folders pull-down with the long folder name cut and ticked">
<img src="images/notes-iphone-longcontent-alert-light.png" width="200" alt="iPhone: the Delete Folder alert naming the long folder in full, wrapped, with the cut name in the title bar behind it">
<img src="images/notes-iphone-longcontent-search-none-light.png" width="200" alt="iPhone: a 90-character search stays on one line in the field showing its end, and No Results repeats the whole search, wrapped">
<img src="images/notes-iphone-longcontent-newfolder-light.png" width="200" alt="iPhone: New Folder with a 70-character name: one line showing the end, red, and the one-sentence error under it">
<img src="images/notes-min-longcontent-light.png" width="180" alt="Minimum 360 by 420: the long note wraps inside the screen">
<img src="images/notes-min-longcontent-list-light.png" width="180" alt="Minimum 360 by 420: the list with the long rows cut to one line each">

Dark versions of the list, folder and alert screens are not rendered; the light ones carry the layout.

**Screens.**

- **Folders** (`NAV-05`, `TYPE-13`): Large Title; All Notes, each folder, Recently Deleted, each a glyph, name and count, the chosen one a tint pill; New Folder at the foot.
- **Notes list** (`LIST-03`, `LAYOUT-03/04`): title is the chosen place; Delete Folder (not for the first folder) and compose trail; while searching, a line says the results come from all folders; search under the bar; Headline group headings over inset cards, Pinned first; rows of a bold title, time and preview, and the folder where it is not obvious; a count beneath.
- **Note**: a toolbar of Folders, Pin and Delete; an Edited line; the text, left aligned, as a readable column of at most 640 points. A deleted note shows its dates and the text, with Recover and Delete.
- **Sheet, alerts, menus**: as in Develop.

**Never changes:** a 50 pt bar with an inline Headline title (`NAV-07`), plain tint bar items (`NAV-10`), Cancel leading and the confirming action trailing (`NAV-11`), 44 pt rows with 16 pt insets, one-sentence errors as footers, destructive items red.

**Sizes (shared component spec):** sidebar `min(280, max(200, w × 0.286))` and list column `min(340, max(280, w × 0.34))` (280 and 333.2 at 980; the same list formula applies at 700 to 899, 283.6 at 834); standard row 44 minimum with 16 inset, 10 vertical padding and a 2 point line gap; sidebar glyph 17 pt in a 24 frame; the "Folders" Large Title 12 above the first row; search field drawn 36 with radius 10, a 44 tall hit area and a 44 × 44 clear button; note page padding 16; alert 270 wide with 44 pt buttons; sheet `min(540, w − 32)`; Footnote 13 is the smallest text. No stroke or darker fill is added for contrast, and the standard controls are drawn as iPadOS draws them (`CTRL-07`, `COLOR-16` limits below). Notes has no segmented control, switch, action bar or icon tile, so there is no tile ring to remove.

**Flexes:** column widths (280 and 333 at 980); at 700 to 899 the folders hide behind a `sidebar.leading` button and open over the list with a dim; below 700 the columns become a stack with back buttons, falling back to "Back" when the title would not fit (`NAV-09`).

**Selection rule** (`NAV-02`): the open note is highlighted in the list when it is shown. Leaving a note (choosing another, changing place, going back) saves what was typed, or deletes the note if it is blank (**Measured**).

### Contrast (measured)

Composited over the real surface:

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on grouped / on row / on the note | 18.82 / 21.00 / 21.00 | 17.01 / 13.94 / 17.01 |
| Secondary label on grouped / on row / on the note | 4.85 / 5.16 / 5.16 | 5.95 / 5.27 / 5.95 |
| Secondary label on the search field | 4.60 | 5.26 |
| Tint text on grouped / row / note | 4.99 / 5.57 / 5.57 | 6.01 / 4.92 / 6.01 |
| Red text on grouped / row / note | 4.83 / 5.38 / 5.38 | 6.03 / 4.94 / 6.03 |
| White on the selected-row tint fill | 5.57 | 5.31 |

The row chevron (tertiary label) is 1.73:1 in light and 2.41:1 in dark; it is drawn as iPadOS draws it, is under the 3:1 `COLOR-16` asks of a meaningful glyph, and the self-test prints it as a `MEASURED known limit` line, neither a pass nor a fail (**accepted**, see [Known limits](#known-limits-and-decisions-needed)).

| State | Why |
| --- | --- |
| Folders | Default; All Notes chosen; counts |
| Note, saving | No indicator: saving is silent when it works |
| Failed save | One banner above the text with Try Saving Again inside it; the typed text stays and leaving the note is refused until it saves |
| Feedback | A short message at the foot of the window: Note deleted with Undo, Recovered to X, Moved to X; announced to assistive technology |
| New blank note | The "Edited" line and the placeholder "Start writing"; it vanishes if left blank |
| Empty | One empty state in the list with a New Note button; Recently Deleted explains the 30 days and offers no button |
| No results | Names the search text so a typo is visible |
| Load failed | A reason and Try Again, because a host that did not answer is not something the person can fix |
| Deleted note | Read-only, with when it was deleted; Recover and Delete are the only actions |
| Delete folder / forever | Alerts: Cancel leading, Delete trailing and red |

## Verify

**Self-test (Measured):** 156 checks pass (four assert the shared sizes: the alert width and the column formulas, now 280 to 340; nine assert the long-content rules in the engine: the 60-character folder name accepted and 70 refused, the title cut to 120 with the whole line kept in the note, the preview and an agent's read left whole, search finding the unbroken line), and two `MEASURED known limit` lines record the chevron contrast. Wrapping, the ellipsis and the absence of sideways scrolling are layout: the self-test cannot measure them and says so (an `INFO` line); they are **Measured by image** in the 13 long-content images. Defects found by the self-test and renders on the way, before the review: the 7 and 30 day boundary of the group headings (the 12 May sample note fell into Previous 30 Days, not May); a day-30 deleted note being swept one day early in the test, which showed the rule is "more than 30 days"; the navigation bar's title floating to the top when a bar had no items.

**Live input:** not driven. Shortcuts exist in the code (⌘N compose, Escape and Return in the sheet) and were not exercised with real key events. The 0.6 second save delay is in the code and was not timed.

**Layout (Measured by image):** window 980×640, iPhone 393×852, landscape 852×393, iPad 11" 834×1194, minimum 360×420, light and dark.

## External review

One read-only reviewer (Opus) was told not to read the shipped app, to run only the self-test and `--render`, and to open no live window. Its findings, with what was done:

| Finding | Disposition |
| --- | --- |
| A failed save lost the typed text when the person chose another note, changed place, deleted, or tapped the open row | Fixed: leaving is refused while a save has failed, delete refuses, re-selecting keeps the draft; 8 tests added (story 009, **Measured**) |
| Delete, recover and move gave no feedback and no Undo; nothing was announced | Fixed: foot-of-window messages with Undo (also Command-Z) for delete; announced in the live window; tested. Announcement itself **not tested** |
| Self-test labels did not match story numbers; a reload was not modelled, so "agent change leaves the draft" passed trivially | Fixed: labels renumbered, `reload` added and tested |
| Load failure appeared twice at 900 and over | Fixed: shown once, in the list; image added |
| The 700 to 899 folders overlay image was identical to the main one; no compact search image; 24 duplicate minimum images | Fixed: a 834-wide overlay image, a stack search image, duplicates removed |
| The failed-save banner was white on white in light mode, and its action sat outside it | Fixed: tinted fill (label 19.08:1 in light, 13.88:1 in dark; tint 5.06 and 4.90), action inside |
| Searching from a folder still said that folder | Fixed: a line "Results from all folders" |
| The More menu held one item | Fixed: a Delete Folder button; the question of a real menu is open on the index |
| Search matched the exact phrase, not words | Fixed: every word, any order (agent search too); tested |
| A 500-character first line hid the preview; CRLF left a line break in the title; blank append accepted; "All Notes" and "Recently Deleted" allowed as folder names | Fixed in the engine, the stories and the API proposal; tested |
| A paste over 20,000 characters was cut silently | Fixed: a count from 19,000 and a message at the limit (**Measured**, the live paste is not tested) |
| Character counting undefined; "a few seconds" untestable; autosave on blur not in the story; new note not focused | Fixed: defined in the NFRs, set at 5 seconds, added to story 002; focus on a blank note is in the code, **not tested live** |
| Agent errors did not quote names; the folder alert counted an open blank note; "the host" is jargon; `read_note` returned no folder; "No Note Selected" shown with no notes | Fixed |
| The list column uses an inline title where `NAV-08` wants a large one | **Accepted**: the Skills window made the same choice and it kept the three columns aligned; revisit at the port |
| The back button is a "‹" character, not the kit chevron (`NAV-09`) | **Accepted** for the prototype; use the kit's chevron at the port |
| Recently Deleted rows do not say which folder a note recovers to | Open: product choice, noted below |
| Keyboard support is ⌘N, Escape and Return; the custom menus could not be closed from the keyboard | Partly fixed: Escape closes the menu and the folders overlay; arrow-key navigation is specified under Handoff specs and **not built** |
| Hand-drawn alert, sheet and menus instead of platform controls | **Accepted** for the prototype (`ImageRenderer`); required at the port |
| Reviewer confirmed the images were rendered after the Swift; 10 re-rendered byte-identical | Confirmed for that earlier build; every image was re-rendered after the fixes with `capture.sh` |
| Final consistency pass: list column 220 to 300 was too narrow for dense lists; selected-row tiles carried a white ring in other apps | **Fixed in the final pass**: content column `min(340, max(280, w × 0.34))`; Notes has no icon tiles and no contrast-only stroke (checked in the Swift), so nothing to remove. All 88 images re-rendered from the committed Swift (the recipe first reproduced the old set 88 of 88 byte for byte); 32 changed, the stack and phone images do not use the column. No row truncated or wrapped differently in a way that breaks a story |

No finding was discarded for relying on implementation details.

**Component size pass (shared spec).** Finding: row line gap 1 and vertical padding 8, sidebar glyphs without a font (13 pt), 36 pt clear button, search field hit area 36, alert 280, note padding 20, list column 320 / 240 to 33 percent, and a Large Title gap of 8 were off the shared spec. Disposition: **fixed**, all re-rendered (88 images) from the changed Swift after reproducing 88 of 88 committed images byte-identically from the old Swift. Note rows already used 10 / 2. The note list's Headline group headers and bold row titles stay (Notes' own pattern, a component in one app only). The banner stays on `fill4` without a stroke (no stroke is added for contrast). No story needed a deviation.

**Long content (overflow rule).** Finding: the design said nothing about content wider than the screen (the open question about a very long first line was the only mention), and the Skills build showed that the omission lets one long word widen a phone page. Disposition: **fixed in the design**: decision 010, an index requirement and a criterion on stories 001, 002, 003 and 005. The prototype already wrapped note text and cut rows, but the pull-down items, the search stand-in and the New Folder name stand-in could wrap or grow: they are now one line each (cut with an ellipsis, or showing the end of the text), 13 images were added, and all 88 existing images were re-rendered from the new Swift: the recipe for each (size, appearance and `--keys`) was first proved by reproducing the committed image byte for byte with the previous build, and every one then rendered byte-identical with the new build, because the edits only touch long-text paths that short text never reaches. Nothing in the existing set changed. The alert keeps the whole folder name on purpose. Self-test 147 to 156.

## Handoff specs

- **Layout:** `ui-split-view` with `sidebar`, `content` and `detail` slots (`LAYOUT-13`); one column below 700; the folders behind a button at 700 to 899.
- **Platform controls to use:** `ui-list variant="sidebar"` and `insetGrouped`, `ui-section` for the list's groups, `ui-search-field`, `ui-empty-state`, `ui-banner`, `ui-alert`, a pull-down menu for Folders and More, a form sheet for New Folder, and a multi-line text view for the note. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `.searchable`, `.alert`, `Menu`, `TextEditor`.
- **Keyboard and assistive technology (Judgement, untested):** ⌘N starts a note; Return adds and Escape cancels in the sheet; arrow keys move through the folders and list; focus goes to the text when a note opens and to the name field when the sheet opens; save results, delete, recover, move and errors are announced; each row's label reads title, time, preview, folder and pinned; Dynamic Type must be adopted (`TYPE-02`).
- **Editing:** the text view offers no formatting, and no smart replacement of dashes in lists (**Judgement**). Folder names are names, so auto-capitalisation is fine.
- **Saving:** save about 0.6 s after typing stops, on blur, on leaving the note; a refresh never replaces text that has not been saved.
- **UIKit mapping:** `NavBar` → `UINavigationBar`; the sidebar → a collection list in the sidebar appearance; `Section_` and the note rows → inset-grouped cells; `AlertView` → `UIAlertController`; `PullDown` → `UIMenu`; the note → `UITextView`.

## Known limits and decisions needed

- **Last save wins:** if a person types in a note an agent appends to, the person's next save replaces the whole text and the agent's line is lost; the self-test records this as current behaviour. A warning or a merge is a product decision.
- **Search in Recently Deleted:** the search field is not offered there, so a deleted note can only be found by scrolling. Whether it should be searchable is open.
- **Long first line:** settled by [decision 010](../decisions/010-long-content-stays-inside-its-box.md): a row title is at most 120 characters and one cut line; the note shows the whole first line, wrapped. The remaining limit is that the full text of a cut row or folder name is one tap away, not shown on hover or in a tooltip.
- **Long content, not tested:** the ellipsis and wrapping are seen in static renders (ImageRenderer draws a stand-in for the text fields and scroll views); a real text field's scrolling, touch panning and pinch zoom on a phone, and Safari's own zoom-out, were not tested. Dark versions of the long list, folder and alert screens were not rendered.
- **Wide windows:** the folders column cannot be hidden at 900 points and over, which Apple's guidance suggests allowing.
- **Row chevron contrast:** 1.73:1 in light and 2.41:1 in dark (3:1 asked by `COLOR-16`); it follows the platform's tertiary label and is no longer strengthened, as Apple's own control has the same ratio. Measured, not asserted.
- **List column:** at 980 the list is 333 wide, 284 at 834; previews are one truncated line ("Oat milk, eggs, spinach, l…"); the title, time and folder stay whole and no story depends on the preview length. The column is not narrowed to fit more.
- **Text sizes:** Dynamic Type was not tested; at larger sizes the columns will need to collapse earlier.
- **Recovery folder:** Recently Deleted rows do not say which folder a note will return to; whether they should is open.
- **Not tested:** live typing, autosave timing, the 0.6 second delay, VoiceOver, hardware keyboards, real device rendering.

## Related

- Story: [Browse notes](../stories/001-browse-notes.md)
- Story: [Write a note](../stories/002-write-a-note.md)
- Story: [Find a note](../stories/003-find-a-note.md)
- Story: [Pin a note](../stories/004-pin-a-note.md)
- Story: [Add and delete folders](../stories/005-organise-in-folders.md)
- Story: [Move a note to another folder](../stories/006-move-a-note.md)
- Story: [Delete and recover a note](../stories/007-delete-and-recover.md)
- Story: [Delete a note forever](../stories/008-delete-forever.md)
- Story: [Recover from a failure](../stories/009-recover-from-a-failure.md)
- Story: [See what agents change](../stories/010-follow-agent-changes.md)
- Decision: [Plain text only](../decisions/001-plain-text-only.md)
- Decision: [Save as you type](../decisions/002-save-as-you-type.md)
- Decision: [The first line is the title](../decisions/003-the-first-line-is-the-title.md)
- Decision: [Keep deleted notes for 30 days](../decisions/004-keep-deleted-notes-for-30-days.md)
- Decision: [Search covers every folder](../decisions/006-search-covers-every-folder.md)
- Decision: [Folders, notes and note: three columns that collapse to a stack](../decisions/007-three-columns-that-collapse-to-a-stack.md)
- Decision: [A blank note is not kept](../decisions/008-a-blank-note-is-not-kept.md)
- Decision: [Deleting a folder sends its notes to Recently Deleted](../decisions/009-deleting-a-folder-deletes-its-notes-into-recently-deleted.md)
- Decision: [Long content stays inside its box](../decisions/010-long-content-stays-inside-its-box.md)
