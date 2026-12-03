---
type: design
---

# Todos window

Design handover for the Todos window. The working prototype is [prototype/Todos.swift](../prototype/Todos.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through the swift-prototypes `capture.sh`); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Todos --selftest`, 140 checks, all passing, plus six MEASURED lines: four standard-control, two icon-tile) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; rule IDs are cited as `NAV-05`, `LIST-03`. Its colours are the tokens in `tokens.css`, written out in the Swift.
2. The [index](../index.md), stories and decisions of this vault.
3. Apple's guidance, fetched with Sosumi: [Split views](https://developer.apple.com/design/human-interface-guidelines/split-views) (persistently highlight the selection in each pane that leads to the detail; account for narrow, compact and intermediate widths), [Lists and tables](https://developer.apple.com/design/human-interface-guidelines/lists-and-tables) (persistent highlight in a navigating list; disclosure indicators drill in), [Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars), [Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets), [Alerts](https://developer.apple.com/design/human-interface-guidelines/alerts).
4. The shape of the iPadOS Reminders app (smart-list cards, My Lists, a composer at the foot) as a convention (**Judgement**: recalled, not re-inspected).

Where the repo departs from Apple on purpose (pre-Liquid Glass look, accessible red and blue), the repo wins.

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering, and **live-window input of any kind** (no window was opened and no key or pointer event was sent; other sessions share the screen). The prototype is a macOS app: text is set at the ramp's point sizes in the system font (the vos font, Inter, is not used). In `--render`, text fields and scroll views are static stand-ins because `ImageRenderer` cannot draw AppKit controls, so images show layout, not live editing; the switch, calendar, menus, sheets and dialogs are hand-drawn so they render. "Today" is fixed at 30 November 2026 so images are repeatable. Treat this as a well-checked proposal.

The design was made from the vault and the styleguide, not from the shipped app.

## Discover

**Objective** (from the [index](../index.md)): capture a todo in seconds, see what needs doing today, and trust that agent changes are on the same board.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening Todos | See what is due and what is left, by list | [Browse todos](../stories/001-browse-todos.md) |
| Someone with a thought | Capture it without leaving the list | [Add a todo](../stories/002-add-a-todo.md) |
| Someone working through a list | Tick off and take back | [Complete and restore a todo](../stories/003-complete-and-restore-a-todo.md) |
| Someone refining | Rename; add notes, a day, a flag | [Rename a todo](../stories/004-rename-a-todo.md), [Set notes, a due day and a flag](../stories/005-set-notes-due-and-flag.md) |
| Someone tidying | Delete, with a way back | [Delete a todo](../stories/006-delete-a-todo.md) |
| Someone organising | Make and remove lists | [Add a list](../stories/007-add-a-list.md), [Delete a list](../stories/008-delete-a-list.md) |
| Anyone hit by a failure | See why and retry | [Recover from a failure](../stories/009-recover-from-a-failure.md) |
| Someone with an agent working | See its changes arrive | [Follow changes an agent makes](../stories/010-follow-agent-changes.md) |

The agent stories ([011](../stories/011-list-todos-as-an-agent.md), [012](../stories/012-add-a-todo-as-an-agent.md), [013](../stories/013-complete-a-todo-as-an-agent.md)) have no screen; their API is in [Agent todos](001-agent-todos.md), and the prototype's engine implements it so the self-test can check it.

**Context:** a VOS window from 360 by 420 up, light and dark, pointer, touch and keyboard.

## Define

Principles (Judgement):

1. Where to look, what to do, then the detail: Lists, todos, todo ([decision](../decisions/007-three-columns-that-collapse-to-a-stack.md)).
2. Capture is one field at the foot of the list, always in reach; the list you are in decides what the todo starts with ([decision](../decisions/006-where-a-new-todo-goes.md)).
3. Ticking is one tap on a 44 point target, and what you ticked is found again under Completed ([decision](../decisions/008-completed-todos-leave-open-lists.md)).
4. Edits are kept as you make them; a way back (Undo) replaces a question on every delete ([decision](../decisions/004-every-edit-is-saved-at-once.md), [decision](../decisions/005-delete-a-todo-at-once-and-offer-undo.md)).
5. An error is one sentence under the field it is about; a failed change says so and offers Retry.
6. Fewer columns at narrower widths, never fewer functions (`LAYOUT-11`).

| Criterion | Tied to | Result |
| --- | --- | --- |
| Smart-list rules, order, counts, empty and no-list states, day labels, overdue | Story 001 | **Measured**, 17 checks |
| Add: where it goes, due and flag by list, limits, blank | Story 002 | **Measured**, 10 |
| Complete, restore, original place, detail closes | Story 003 | **Measured**, 5 |
| Rename: trim, blank keeps, limit | Story 004 | **Measured**, 4 |
| Notes limit, due set, impossible and badly written days refused, flag, detail closes, due draft kept on Cancel and applied on Save | Story 005 | **Measured**, 13 |
| Delete at once, Undo, Undo dropped with its own list only | Story 006 | **Measured**, 5 |
| Add list: next colour, cycle, blank, duplicate in any case, 60 limit | Story 007 | **Measured**, 7 |
| Delete list: only inside a list and when more than one, todos go, All, last list kept | Story 008 | **Measured**, 5 |
| Failure: a refused change keeps the typed text and changes nothing, banner, Retry, load failure | Story 009 | **Measured**, 8 |
| Agent changes close the open todo | Story 010 | **Measured**, 1 |
| Agent list, add, complete: every sentence, limits, 500 cap, no change on refusal | Stories 011 to 013 | **Measured**, 19 |
| Text at least 4.5:1 on its real surface; tile glyphs and checkbox ring at least 3:1; both appearances | Accessibility NFR | **Measured**, 46 (table below). The switch is drawn as Apple draws it and is reported under Known limits, not asserted |
| Row at least 44 high, checkbox 44 by 44, inset 16, bar 50, card radius 10, switch 51 by 31 in a 51 by 44 target, alert 270 wide, form-label column 96, smart-list count 28 bold, sheet body margin 16 | `LAYOUT-03/04/14` | **Judgement**: set in the Swift and seen in the images, not measured by script |
| Swatches and calendar days at least 44 wide at 360 | `A11Y-01` | **Judgement, not met**: with the shared 16 pt sheet margin, (360 − 32 − 32) / 7 = 42.3 wide (44 tall); see Known limits |
| Every control reachable by keyboard; announcements | Accessibility NFR | **Not tested** |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | A list with an inline details panel; Lists and todos only; Lists, todos, details | The first two were reasoned, not built: an inline panel pushes rows around while ticking; two columns hide the details behind a push on iPad. The three-column split keeps the list and the details side by side and collapses to a stack. | Lists, todos, details |
| Smart lists | A flat sidebar; cards with counts | Counts are the answer to "what is due" before opening anything; cards make them large. Cards were built; a flat row version was reasoned only. | Five cards, then My Lists |
| The checkbox | Leading circle; trailing; a swipe action only | A leading circle is the Reminders and Lists convention (Judgement), and the 44 point target sits apart from the row's open target. | Leading 44 by 44 circle with a 24 point ring |
| Where details live | Inline expand; a push; the third column | Built as the third column, and as a pushed screen at narrow widths. | Third column; push when narrow |
| Picking a day | Typed field; a month grid with quick days | A typed day invites bad dates ([decision](../decisions/003-dates-are-days-not-times.md)). A month grid plus Today, Tomorrow, Next Week was built; a system date picker cannot render under `ImageRenderer`, so the grid is hand-drawn. | Sheet with quick days, a month and Clear Date |
| Overdue | Red only; semibold only; both | Colour alone fails for some people; bold alone is weak. Red on the row is 5.38:1 (light) and 4.94:1 (dark). | Red and semibold |
| Delete a todo | Confirm; at once with Undo | A question on every delete is tapped through. | At once, with an Undo toast above the field |
| Delete a list | Confirm; Undo | Many todos go with it; the alert names the list and says so. | Alert (`MODAL-10/12`) |
| Add a list | A sheet; an inline field | A name and a colour is a two-field form; the sheet matches the iPadOS pattern for creating a list. | Form sheet |
| Narrow widths | Three columns always; hide Lists; stack | **Judgement**, carried from the sibling Skills window's review: columns truncate below 900. Not rebuilt here. | Three at 900 and up, Lists behind a button 700 to 899, stack below 700 |
| Tile colours | A fixed palette; the `--ios-*` tokens with the better glyph | White on yellow is 1.6:1; picking black or white per tile passes 3:1 on all eight in both appearances (**Measured**). | Tokens, glyph chosen by contrast |

## The design

<img src="images/todos-window-light.png" width="720" alt="Todos at 980 by 640, light: Lists with five smart-list cards and four lists, Today with four todos and one overdue, and the details of Call the dentist">
<img src="images/todos-window-dark.png" width="720" alt="The same window, dark">

<img src="images/todos-due-window-dark.png" width="520" alt="The Due sheet, dark: Today, Tomorrow and Next Week, November 2026 with the 30th chosen, and Clear Date">
<img src="images/todos-own-window-light.png" width="520" alt="The Work list open with Send the Q4 report in the details, light">
<img src="images/todos-completed-window-light.png" width="520" alt="Completed, light: two ticked todos with filled checkboxes and dimmed titles">

<img src="images/todos-menu-window-light.png" width="360" alt="The list's More menu under its button: Delete List in red">
<img src="images/todos-delete-list-window-dark.png" width="360" alt="Delete List alert, dark: Cancel leads, Delete is red and trails">
<img src="images/todos-newlist-error-window-light.png" width="360" alt="New List sheet with the name groceries in red and one sentence under it saying the name is taken; the red colour is chosen">
<img src="images/todos-toasted-window-dark.png" width="360" alt="The Deleted confirmation with Undo above the new-todo field, dark">
<img src="images/todos-fail-window-dark.png" width="360" alt="A failed change: a banner with one sentence and Retry over the foot of the todos, dark">

<img src="images/todos-ipad-11-light.png" width="260" alt="iPad 11 inch portrait, light: Lists hidden behind a button; the todos and the details share the width">
<img src="images/todos-sidebar-ipad-11-dark.png" width="260" alt="The same size with the Lists column shown over the todos, dark">
<img src="images/todos-iphone-library-light.png" width="200" alt="iPhone: Lists as the first screen of a stack, light">
<img src="images/todos-iphone-own-light.png" width="200" alt="iPhone: the Groceries list with chevrons and a back button to Lists">
<img src="images/todos-iphone-overdue-dark.png" width="200" alt="iPhone: Renew passport details, dark, Due shown in red">
<img src="images/todos-iphone-nolists-dark.png" width="200" alt="iPhone: no lists, dark: five empty cards, the sentence Add a list to keep todos in, and New List">
<img src="images/todos-iphone-faildetail-light.png" width="200" alt="iPhone: a failed change shown over the foot of the details, with Retry">

More states, each in light and dark (replace `light` with `dark`): [empty list](images/todos-empty-window-light.png), [load failed, whole window](images/todos-loadfail-window-light.png), [load failed, iPhone](images/todos-iphone-loadfail-light.png), [a long title in the details](images/todos-iphone-title-long-light.png), [a 60-character-plus list name refused](images/todos-iphone-newlist-long-dark.png), [text in the field](images/todos-iphone-draft-light.png), [iPad mini](images/todos-ipad-mini-light.png), [iPad 13 inch](images/todos-ipad-13-light.png), [iPhone landscape](images/todos-iphone-landscape-light.png), [minimum 360×420](images/todos-min-light.png), [minimum, a list](images/todos-min-own-light.png), [minimum, Lists](images/todos-min-library-light.png), [minimum, Due sheet](images/todos-min-due-light.png), [minimum, delete list](images/todos-min-delete-list-light.png).

**Screens.**

- **Lists** (`NAV-05`, `TYPE-13`): Large Title, five cards (tile, large count, name; the open one a tint-filled card), "My Lists" as an inset-grouped card with a coloured tile, name and count per list, and New List pinned at the foot.
- **Todos** (`LIST-03`, `LAYOUT-03/04`): a Large Title with a "N Todos" count, rows on one inset-grouped card (checkbox, title, a line of list name, Flagged, day, then notes), the open todo a full-width tint row, the new-todo field and Add at the foot. A More button holds Delete List inside a list only.
- **Details**: title, Notes, a Details card (Due with a chevron, Flagged switch, the list), and Delete Todo in red on its own card. Title and notes are saved as typed; a blank title keeps the old one.
- **Sheets, alert, menu, toast, banner**: as in Develop.

**Never changes:** a 50 pt bar with an inline Headline title (`NAV-07`), plain tint bar items (`NAV-10`), Cancel leading and the confirming action trailing (`NAV-11`), 44 pt rows with 16 pt insets, one-sentence errors as footers, destructive actions red.

**Flexes:** column widths (Lists `min(280, max(200, w × 0.286))`, todos `min(340, max(280, w × 0.34))`, details the rest; the Lists overlay is 280); at 700 to 899 the Lists column hides behind a `sidebar.leading` button and opens over the todos with a dim; below 700 the columns become a stack with back buttons, falling back to "Back" when the title would not fit (`NAV-09`).

**Selection rule** (`NAV-02`): the open todo is always in the list. Completing it, clearing its flag in Flagged, or moving its day out of Today closes it; deleting a list shows All. All **Measured** in the self-test.

**Colours** (**Measured**, composited over the real surface):

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on row / on grouped | 21.00 / 18.82 | 13.94 / 17.01 |
| Secondary label on grouped / on row | 4.85 / 5.16 | 5.95 / 5.27 |
| Tint text on grouped / on row | 4.99 / 5.57 | 6.01 / 4.92 |
| Red text (overdue, destructive) on row / grouped | 5.38 / 4.83 | 4.94 / 6.03 |
| White on the selected-row tint fill | 5.57 | 5.31 |
| Checkbox ring on row | 5.16 | 5.27 |
| Switch on-track (system green) against row, **MEASURED known limit** in light | 2.22 | 6.89 |
| Switch off-track against row, **MEASURED known limit** | 1.27 | 1.52 |
| Tile glyph on each of eight tiles (white or black, whichever is higher) | all 3 or more | all 3 or more |

| State | Why |
| --- | --- |
| Lists | Default on a narrow window; counts first |
| Todos, a list | A todo's list name is left off because the title says which list it is |
| Todos, a smart list | Rows say which list each todo is in |
| Empty list | One empty state: "Type one below." where adding is possible |
| Completed | No composer; "Nothing has been completed yet." when empty |
| No lists | The Lists column explains and offers New List; the todo column says why it is empty and hides the field |
| Details | Saved as typed; the footer says why a title or notes will not save |
| Overdue | Red and semibold, never colour alone |
| Due sheet | Save keeps, Cancel keeps nothing; Clear Date is unavailable with no day |
| Delete todo | At once; a toast offers Undo above the field |
| Delete list | Alert: Cancel leading, Delete trailing and red |
| Failed change | A banner over the foot of the todos (and of the details on a stack) with Retry; nothing changes and typed text stays |
| Load failed | A reason and Try Again, because a host that did not answer is not something the person can fix |

## Verify

**Self-test (Measured):** 140 checks pass (`Todos --selftest`; two switch checks became MEASURED lines in the component size pass). The first run found one wrong expectation (the next list colour after four lists is green, not yellow: the test, not the engine). The review then found tests that proved nothing and a missing failure path (see External review), which are fixed.

**Live input:** not driven. Shortcuts exist in the code (Escape and Return in sheets, ⌘⇧N for New List, ⌘Z for Undo Delete) and were not exercised with real key events. No window was opened.

**Layout (Measured by image):** window 980×640, iPhone 393×852, landscape 852×393, iPad mini 744×1133, iPad 11" 834×1194, iPad 13" 1032×1376, minimum 360×420, light and dark; menus, sheets and dialogs are rendered from the column that owns their button.

## External review

One independent read-only reviewer (Opus) ran, told not to read the shipped app, and re-rendered about 45 of the images (all but the six Due images matched byte for byte, which is finding 2). Findings and what was done:

| Finding | Disposition |
| --- | --- |
| The handover still had placeholders, and seven Define counts did not match the self-test | **Fixed**: counts taken from the check-name prefixes; the self-test then had 142 checks |
| Six Due-sheet images were not from the current Swift, and the sheet filled the whole window | **Fixed**: the sheet is the size of its content and scrolls only when the window is shorter; every image was deleted and re-rendered |
| Overdue day in the details was colour only | **Fixed**: semibold as well, in the details and the list |
| Title and notes saved only on Return; moving away lost them | **Fixed**: saved as typed (a blank title keeps the old one); stated in decision 004 and here |
| A failed change was invisible on a stack, and "typed text is kept" was not tested | **Fixed**: the engine has a host-down state that refuses every change and keeps the field; the banner shows over the todos and over the details on a stack; 5 new checks |
| Load failure drew two panels from 700 points up | **Fixed**: one full-window state; image added |
| The Undo images showed a todo that was still in the list | **Fixed**: the `toasted` key deletes the todo; the offer sits over the todos column |
| Undo: no ⌘Z, no spoken name, an unspecified timeout, dropped on any list deletion | **Fixed** in story 006, decision 005 and the Swift (⌘Z, "Undo Delete", dropped only with its own list). **Open**: the 10 second wait while hovered or focused is specified, not built |
| Swatches and calendar days were 40 wide at 360 | **Fixed** by narrower sheet margins; arithmetic only (see Define) |
| Cards inside the sheets and alert cast shadows on their own contents | **Fixed**: `compositingGroup()` |
| Story 008 said the Lists column; the engine shows All | **Fixed**: the story says All, in every layout; tested |
| The agent API had no event for another window's change | **Fixed**: the event fires after any change |
| Several "Measured" checks only restated their setup | **Fixed**: replaced with real paths (Save and Cancel on the due draft, the empty messages, the counts as literals, a refused add); one check that proved nothing was removed |
| Decision 006 called the first list "the one every person has"; decision 001 contradicted `flagged` on add | **Fixed**: both reworded; the field now reads "New Todo in Reminders" |
| Agent sentences told an agent to add a list; the limit sentences did not name the field | **Fixed**: "There are no lists yet."; "A title can have at most 500 characters."; "Notes can have at most 2,000 characters." |
| The calendar began on Sunday beside en_GB dates; the duplicate-name sentence echoed the typed case; "By construction" was an unlabelled evidence class | **Fixed**: Monday first; the sentence names the existing list; relabelled **Judgement** |
| The No Lists image showed the todos column with no New List button | **Fixed**: the image shows the Lists column |
| ⌘⌫ clashed with deleting to line start; the Lists overlay had no Escape | **Fixed**: the shortcut was dropped; Escape closes the overlay |
| ⌘⇧N is unavailable while Lists is hidden below 900 | **Accepted**: New List is reached from the Lists column; noted in Handoff specs |
| "Today" and the red dates are not refreshed at local midnight in the prototype | **Open**: required in the index NFR, not built |
| Sheets are cards floating at the top on compact widths, not bottom sheets (`MODAL-18`); cancelling New List with a typed name does not ask (`MODAL-17`) | **Accepted** for the prototype (`ImageRenderer`); open question in the index for the second |
| Hand-drawn switch, segmented swatches, calendar, alert and menus instead of platform controls | **Accepted** for the prototype; required at the port (Handoff specs) |

## Component size pass

Sized to the shared component spec; a committed image was first reproduced byte for byte, then all 114 images were re-rendered from the changed Swift.

| Finding | Disposition |
| --- | --- |
| Smart-list counts were 26 bold, off the type ramp | **Fixed**: 28 bold (Title 1) |
| Alert 280 wide | **Fixed**: 270 |
| New List and Due sheet bodies inset 8 from the sheet edge; Name label column 64 | **Fixed**: 16 and 96 |
| Switch used a darker green and a grey off track; selected-row tiles had a white ring | **Fixed**: system green, plain grey, no outline, thumb with shadow centred in its row; ring removed; contrast measured under Known limits |
| Lists column 30 percent, 220 to 300 | **Fixed**: `min(280, max(200, w × 0.286))`, overlay 280 |
| Calendar days and swatches 42.3 wide at 360 | **Accepted**: Known limits |

## Final consistency pass

A committed image was first reproduced byte for byte (114 of 114) from the committed Swift, then all 114 images were re-rendered from the changed Swift.

| Finding | Disposition |
| --- | --- |
| Todos column deviated to 36 percent, 260 to 360 | **Fixed**: the shared `min(340, max(280, w × 0.34))`; the list name no longer truncates; the row's list name is single-line with tail truncation and the day never truncates |
| White ring on selected-row icon tiles | **Confirmed gone**; no other contrast-only stroke on a control remains; tile against selected fill measured under Known limits |

## Handoff specs

- **Layout:** `ui-split-view` with `sidebar`, `content` and `detail` slots (`LAYOUT-13`); one column below 700; Lists behind a button at 700 to 899 (HIG split views at intermediate widths).
- **Platform controls to use:** `ui-list variant="sidebar"` and `insetGrouped`, `ui-row` with `icon` and `icon-color` for tiles, `ui-section` with `footer-tone="error"`, `ui-empty-state`, `ui-banner`, `ui-alert`, a pull-down menu, a switch, a date picker (graphical) in a form sheet for Due, and a form sheet for New List. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `Toggle`, `DatePicker(.graphical)`, `.alert`, `.sheet`.
- **Keyboard and assistive technology (Judgement, untested):** Return adds a todo from the field and confirms a sheet; Escape cancels a sheet or closes the Lists overlay; arrow keys move through the Lists column and the todos; ⌘Z undoes a delete; ⌘⇧N adds a list from the Lists column (not available while Lists is hidden); Space toggles a focused checkbox; focus goes to the first field when a sheet opens and returns to its button when it closes; after a todo leaves a list focus moves to the next row, or to the new-todo field when none is left; delete, Undo, errors and agent additions are announced; each checkbox is named "Mark \<title\> done"; each card and row has one spoken label with its count; Dynamic Type must be adopted (`TYPE-02`).
- **Editing fields:** titles and notes are prose, so the system's capitalisation and correction apply; list names are labels, with capitalisation on.
- **UIKit mapping:** `NavBar` → `UINavigationBar`; the Lists cards → a compositional-layout grid cell above an inset-grouped list in the sidebar appearance; `Section_` and `Row` → inset-grouped cells; `IconTile` → the row's icon tile; `AlertView` → `UIAlertController`; `Banner` and `Toast` → the kit's `ui-banner` and a snackbar; `DueSheet` → a form sheet with `UICalendarView`.

## Known limits and decisions needed

- **Moving and renaming:** the details show the list read-only; a todo cannot move to another list and a list cannot be renamed or recoloured. Product decision.
- **Undo:** the offer is specified to stay at least 10 seconds and while hovered or focused; the prototype never times it out. Whether it also covers completing and deleting a list is not decided.
- **Cancelling New List:** typed text is lost without a question (`MODAL-17`); product decision.
- **Midnight:** "Today" and red days are fixed in the prototype; refreshing at local midnight is specified, not built.
- **Search:** there is none; All is only scrollable. Product decision.
- **Overdue grouping:** overdue todos are mixed into Today by day with red dates; an Overdue heading is not designed.
- **Sidebar at wide widths:** Lists cannot be hidden at 900 and up.
- **Tall sidebar:** at 980 by 640 the fourth list sits under the New List bar until scrolled, and at 360 by 420 My Lists is below the five cards; the Lists column scrolls (not tested live).
- **Minimum size:** at 360 by 420 the Due sheet is taller than the window, so it fills it and scrolls; the image shows only its top. Not tested live.
- **Disabled controls:** a disabled Add or Save is label-tertiary at 1.73:1 (light) and 2.41:1 (dark); disabled controls are exempt from contrast, but it is faint.
- **Open accessibility and keyboard work:** listed under Handoff specs; none of it is tested live.
- **Standard-control contrast (component size pass, user decision D1):** the switch is Apple's look (system green on, plain grey off, no outline), so its parts are below the 3:1 that `COLOR-16` asks for a part that shows state. Measured and reported, not asserted: on-track against the row 2.22 (light) and 6.89 (dark); off-track 1.27 (light) and 1.52 (dark). The thumb's side also carries On and Off, and the row label names the setting. The selected-row icon tiles no longer have a white ring.
- **Due sheet and swatches at 360:** the shared 16 pt sheet margin leaves calendar days and colour swatches 42.3 wide (44 tall) at the 360 minimum, under the 44 of `A11Y-01`; wider windows are unaffected.
- **Todos column width:** the shared `min(340, max(280, w × 0.34))`, no deviation. At 280 the row's text area is about 216 wide and the longest usual line, "Reminders · Flagged · Today", is about 193, so the list name no longer truncates to "Remind…". If a long list name must truncate, the line is one line and only the list name gives way (tail); Flagged and the day always show whole.
- **Selected-row icon tiles (final pass, user decision 2):** no ring, so the tile sits directly on the row's tint fill. Measured and reported, not asserted: tile against the selected fill 1.35 (blue, the lowest) to 3.68 (light) and 1.46 to 3.76 (dark). The row highlight and its text carry the selection. The checkbox circle is the control itself and keeps its outline; the 0.5 pt separator on the banner, toast and sheet is the standard floating-surface edge, not a contrast stroke on a control.
- **Smart-list card labels at about 900:** with the Lists column at 257 wide, "Scheduled" and "Completed" truncate to one line with an ellipsis; at 980 and above they fit. Single-line truncation, accepted.
- **Text sizes:** Dynamic Type was not tested; at larger sizes the columns will need to collapse earlier.

## Related

- Story: [Browse todos](../stories/001-browse-todos.md)
- Story: [Add a todo](../stories/002-add-a-todo.md)
- Story: [Complete and restore a todo](../stories/003-complete-and-restore-a-todo.md)
- Story: [Rename a todo](../stories/004-rename-a-todo.md)
- Story: [Set notes, a due day and a flag](../stories/005-set-notes-due-and-flag.md)
- Story: [Delete a todo](../stories/006-delete-a-todo.md)
- Story: [Add a list](../stories/007-add-a-list.md)
- Story: [Delete a list](../stories/008-delete-a-list.md)
- Story: [Recover from a failure](../stories/009-recover-from-a-failure.md)
- Story: [Follow changes an agent makes](../stories/010-follow-agent-changes.md)
- Decision: [Smart lists are fixed and computed](../decisions/002-smart-lists-are-fixed-and-computed.md)
- Decision: [Dates are days, not times](../decisions/003-dates-are-days-not-times.md)
- Decision: [Every edit is saved at once](../decisions/004-every-edit-is-saved-at-once.md)
- Decision: [Delete a todo at once and offer Undo](../decisions/005-delete-a-todo-at-once-and-offer-undo.md)
- Decision: [The list you are in decides where a new todo goes](../decisions/006-where-a-new-todo-goes.md)
- Decision: [Lists, todos and todo: three columns that collapse to a stack](../decisions/007-three-columns-that-collapse-to-a-stack.md)
- Decision: [Completed todos leave the open lists](../decisions/008-completed-todos-leave-open-lists.md)
- Decision: [List names are unique](../decisions/009-list-names-are-unique.md)
- Decision: [New lists take the next colour, and it can be changed](../decisions/010-new-lists-take-the-next-colour.md)
