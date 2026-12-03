---
type: design
---

# Processes window

Design handover for the Processes window. The working prototype is [prototype/Processes.swift](../prototype/Processes.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through the `swift-prototypes` capture script and a small wrapper that calls the same `--render`); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Processes --selftest`, 131 checks, all passing; standard-control contrast limits are printed as `MEASURED KNOWN-LIMIT` lines, not asserted) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; its tokens are written out in the Swift. Where the repo departs from Apple on purpose (accessible secondary label and red and blue), the repo wins.
2. The vault: [index](../index.md), stories and decisions. They came from a research brief about the app as it behaves today. The design was made from the vault, the styleguide and Apple's guidance, not from the shipped app's source, and a difference from the shipped app is not a defect.
3. Apple's guidance, fetched with Sosumi: [Alerts](https://developer.apple.com/design/human-interface-guidelines/alerts) (use an alert for an uncommon destructive action, not merely to inform; Cancel leading and the default trailing; the destructive style only for an action the person did not choose deliberately; Escape cancels) and [Split views](https://developer.apple.com/design/human-interface-guidelines/split-views) (highlight the selection in each pane; account for narrow, compact and intermediate widths on iPad).

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards and real iOS or iPadOS rendering. **Live-window input was not tested**: no window was opened and no key or pointer event was sent; the prototype was only built, self-tested and rendered. The prototype is a macOS app with the system font standing in for Inter. In `--render`, scroll views are static stand-ins that show the top of the content and clip the rest (the inspector's Related section is below the fold in the wide window), and text fields are drawn as text, so the images show layout, not live editing or scrolling. The machine is a small invented sample (15 processes, one 8-core machine), not a measurement of any real machine.

**Images.** After the component-size pass (below) all 30 images were re-rendered from the changed Swift, with the keys, size and appearance each file name states; the recipe was first proved by rendering the 30 images from the Swift as committed and getting every file byte for byte. The main window in light and dark, the confirmation, the minimum size, an iPad mini and a phone image were viewed again. Before that, after the review fixes every image was re-rendered from the current Swift. The images that show something the fixes changed (the has-quit and reused states, the zombie, the pinned search result, the first-failure state, the Force alert) were viewed again; the others were re-rendered unchanged in layout and were viewed in the round before, not again. Each state was rendered in light and dark, and only the images that were looked at are kept and shown: the appearance shown for each state is the one that was viewed.

## Discover

**Objective** (from the [index](../index.md)): see at a glance what is using the machine, find the program responsible, and end it safely.

| Person | Need | Story |
| --- | --- | --- |
| Someone whose machine is slow | See the busiest programs first | [See what is running](../stories/001-see-whats-running.md), [Sort the list](../stories/003-sort-the-list.md) |
| Someone looking for one program | Find it by name or PID | [Find a process](../stories/002-find-a-process.md) |
| Someone watching a program | Choose how often it updates | [Choose how often to refresh](../stories/004-choose-how-often-to-refresh.md) |
| Someone who found a suspect | Read everything about it, then trace its parent and children | [Inspect a process](../stories/005-inspect-a-process.md), [Follow a program's parent and children](../stories/006-follow-parent-and-children.md) |
| Someone with a hung program | Ask it to quit, then stop it | [Ask a program to quit](../stories/007-ask-a-program-to-quit.md), [Force a program to stop](../stories/008-force-a-program-to-stop.md) |
| Someone ending a program | Be sure it is the right one, and know why not | [End only the program I chose](../stories/009-end-only-the-program-you-chose.md), [Understand why a program cannot be ended](../stories/010-understand-why-a-program-cannot-be-ended.md) |
| Someone wondering why it is slow | See load, memory, swap, disks and network | [See how busy the machine is](../stories/011-see-how-busy-the-machine-is.md), [See each part of the machine](../stories/012-see-each-part-of-the-machine.md) |
| Anyone under strain | Keep seeing something when a reading fails | [Keep working when a reading fails](../stories/013-keep-working-when-a-reading-fails.md) |
| Anyone in a small window | Every function reachable | [Use a narrow window](../stories/014-use-a-narrow-window.md) |

**Context:** a VOS window from 360 by 420 points up, light and dark, pointer, touch and keyboard, on a machine that may be a Mac, a Linux box or Windows.

## Define

Principles (Judgement):

1. The list is for scanning and comparing: name, PID, user, CPU and memory are all on the row, so no one opens a process to rank it ([decision](../decisions/007-busiest-first-ties-by-lower-pid.md)).
2. Reading comes before acting. The inspector shows the program, and the two ways to end it sit directly under its name ([decision](../decisions/012-actions-sit-under-the-header.md)).
3. Ending is slow and explicit: two separate buttons, a confirmation that says what will happen, and no silent escalation ([decision](../decisions/002-two-ways-to-end-never-silently-escalated.md), [decision](../decisions/003-confirm-every-ending.md)).
4. Say why, never just no: a disabled action carries its reason ([decision](../decisions/005-say-why-ending-is-unavailable.md)).
5. The window is never blank: the last good reading stays when one fails ([decision](../decisions/009-keep-the-last-good-reading.md)).
6. Fewer panes at narrower widths, never fewer functions ([decision](../decisions/006-three-columns-that-collapse-to-a-stack.md)).

| Criterion | Tied to | Result |
| --- | --- | --- |
| List: order, tie-break, unmeasured CPU last, empty and loading states, units | Story 001 | **Measured**, 10 checks |
| Search by name (contains, ignoring case) and PID (starts with) | Story 002 | **Measured**, 5 |
| Sort four ways, ties by lower PID | Story 003 | **Measured**, 6 (the sort checkmark is **Not tested**) |
| Interval options, default, Never, put-away window does not read | Story 004 | **Measured**, 5 (readings never overlapping and reading again on host reconnect are **Not tested**) |
| Inspector contents, in-place update | Story 005 | **Measured**, 4 |
| Parent and children, follow, gone program | Story 006 | **Measured**, 4 |
| Terminate: asks first, Cancel sends nothing, one request, ignored stays, never Force | Story 007 | **Measured**, 9 |
| Force: asks first, stops, Windows offers only Force | Story 008 | **Measured**, 6 |
| Reused PID, already quit, cap of 64, backend restart, choose again | Story 009 | **Measured**, 9 |
| Refusal sentences: system, self, just started, cannot ask | Story 010 | **Measured**, 6 |
| Overview: two readings, rates, memory fractions, panes, no load average | Stories 011, 012 | **Measured**, 7 |
| Failed reading keeps the last good one and recovers | Story 013 | **Measured**, 2 |
| Layout thresholds and Back chain | Story 014 | **Measured**, 5 |
| Text 4.5:1 on its real surface, graphics 3:1, both appearances | Readability NFR | **Measured**, 52 (tables below) |
| Rows at least 44 high (a two-line process row about 62), bar 50, section radius 10, 16 point inset | `LAYOUT` rules | **Measured by image** |
| Every control reachable by keyboard; announcements | Accessibility NFR | **Not tested** |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | A table of columns (name, PID, user, CPU, memory) with an inspector sheet; sidebar, list, inspector | The columns idea was reasoned, not built: five columns do not fit 360 points, and the brief wants a narrow window to work. The split view was built. | Sidebar, list and inspector ([decision](../decisions/006-three-columns-that-collapse-to-a-stack.md)) |
| The list row | Name and PID only; the full row with user, CPU and memory | Built the full row: a tile, name, `PID · user`, CPU and memory right-aligned in tabular digits. It keeps the five columns of a Task Manager in two lines, about 62 points. | Full row |
| What "This Machine" is | A dashboard of charts; usage tiles above a list of panes | Charts are out of scope (no history). The tiles give the four usage figures with a bar, and the rows below give the rest; each opens its detail in the third column, so the structure matches the Processes view. | Tiles and rows, detail in the third column |
| Where Terminate and Force Terminate sit | A section at the foot of the inspector; the navigation bar; two buttons under the header | The foot version was built first and was below the fold in every render of the 980 by 640 window (**Measured by image**). The bar has no room for a reason line. | Two buttons under the header with the reason beneath ([decision](../decisions/012-actions-sit-under-the-header.md)) |
| Confirmation | An alert for each; an action sheet; none for Terminate | HIG: an alert confirms an uncommon destructive action, and an action sheet offers choices about an action the person started. There is only one choice here (confirm or not). Terminate is reversible in effect (the program may ignore it) but still asks, as the brief requires. | Alert, Cancel leading, confirm trailing, Escape cancels |
| Colour of the confirm button | Red for both; red for neither; red for Force only | HIG reserves the destructive style for an action not deliberately chosen, which argues for neither. Force loses unsaved work. | Red for Force only, Cancel bold and holding Return on that alert: `MODAL-12` requires it and the styleguide outranks Apple here (**Reviewed**) |
| Reporting the result | An alert; a toast; a card in the inspector | An alert would only inform and would hide the list. A toast disappears before it is read. | Card in the inspector, below the buttons ([decision](../decisions/011-report-results-in-the-inspector.md)) |
| A program that has quit | Remove it from the list; keep it shown | The brief keeps it visible. It is pinned at the top of the list, marked "Has quit", with dashes instead of its last usage, so the open item is always in the list (`NAV-02`) and no stale figure reads as current. | Pinned row and "Has quit" chip with a glyph, not colour alone |
| Menus for sort and interval | Segmented control; pull-down menus | A segmented control for four sorts takes a whole row in a 300 point list. A pull-down per setting costs one bar item each. | Two pull-down menus from the list's bar, the current choice checked |
| Tile colours | A fixed hash palette; one colour | A tile per process gives a stable visual identity from the name; the glyph is white or black whichever has more contrast (**Measured**, 18 checks of at least 3:1). | Hashed palette from the tokens |

## The design

<img src="images/processes-window-light.png" width="720" alt="Processes at 980 by 640, light: the sidebar with Processes (15) and This Machine, the list of processes with tile, name, PID and user, CPU and memory, and postgres open in the inspector with Terminate and Force Terminate under its header">
<img src="images/processes-window-dark.png" width="720" alt="The same window, dark">

<img src="images/processes-window-overview-light.png" width="720" alt="This Machine, light: usage tiles for Processor, Memory, Swap and Disks above rows for Load Average, Network and Machine; Processor is open with the load of each of eight cores">
<img src="images/processes-window-confirm-terminate-light.png" width="520" alt="Terminate confirmation, light: an alert titled Terminate postgres with Cancel leading and Terminate trailing, over the dimmed window">
<img src="images/processes-iphone-confirm-force-dark.png" width="200" alt="iPhone, dark: Force Terminate confirmation saying postgres stops at once and cannot save its work, with Force Terminate in red">
<img src="images/processes-window-done-dark.png" width="520" alt="After Terminate, dark: a card under the buttons says Asked postgres to quit., and postgres is still running and listed">
<img src="images/processes-window-menu-sort-light.png" width="520" alt="The Sort By pull-down menu, light, with CPU checked, over the list">

<img src="images/processes-window-quit-dark.png" width="520" alt="A program that has quit, dark: node is pinned at the top of the list as Has quit and its inspector shows a Has quit chip, disabled buttons and That program has quit.">
<img src="images/processes-window-notheld-light.png" width="520" alt="After a backend restart, light: postgres stays shown, both buttons disabled, and the line reads Choose the program again: Processes no longer holds it.">
<img src="images/processes-iphone-fresh-light.png" width="200" alt="iPhone, light: node just started; both buttons disabled and the line says Processes cannot tell node apart from another program yet">
<img src="images/processes-window-reused-light.png" width="520" alt="A reused PID, light: node has quit and is pinned at the top of the list marked Has quit with dashes for usage, while python3, which now has PID 4021, is listed below and is not chosen">
<img src="images/processes-window-zombie-light.png" width="520" alt="A zombie, light: defunct-job with both buttons disabled and the line saying it has already exited and only the program that started it can clear it">
<img src="images/processes-window-search-pinned-light.png" width="520" alt="A search for node, light, with postgres still chosen: postgres stays at the top of the results and highlighted, node below it">
<img src="images/processes-window-windows-light.png" width="520" alt="On a system that can only stop a program at once, light: only Force Terminate is offered, with a line that says so">
<img src="images/processes-window-related-light.png" width="520" alt="postgres: writer chosen, light, showing its own usage and command">

<img src="images/processes-window-overview-first-dark.png" width="520" alt="First reading, dark: the processor tile shows a dash and Needs two readings, Network shows a dash, and the Processor pane says CPU needs two readings. It appears after the next refresh.">
<img src="images/processes-window-overview-load-dark.png" width="520" alt="A system with no load average, dark: Load Average is open and says This machine did not report any">
<img src="images/processes-window-failed-light.png" width="520" alt="A failed reading, light: a banner above the list says This machine could not be measured. The last reading is still shown., and the caption says Showing the last reading">
<img src="images/processes-window-search-none-light.png" width="520" alt="Search with no match, light: No Results names zzz; the inspector says No Process Selected">
<img src="images/processes-iphone-firstfail-light.png" width="200" alt="iPhone, light: the first reading failed; Couldn’t Read the Machine, This machine could not be measured., and Try Again">
<img src="images/processes-window-loading-light.png" width="520" alt="Before the first reading, light: Reading the Machine">

<img src="images/processes-ipad-13-dark.png" width="260" alt="iPad 13 inch portrait, dark: three columns">
<img src="images/processes-ipad-mini-light.png" width="260" alt="iPad mini portrait, light: the sidebar is hidden behind a button; the list and the inspector share the width">
<img src="images/processes-ipad-mini-sidebar-light.png" width="260" alt="The same size with the sidebar shown over the list and a dim, light">
<img src="images/processes-iphone-landscape-light.png" width="420" alt="iPhone landscape, light: the list and inspector side by side">
<img src="images/processes-iphone-sidebar-light.png" width="200" alt="iPhone: the sidebar as the first screen of a stack">
<img src="images/processes-iphone-list-light.png" width="200" alt="iPhone: the process list with chevrons and a back button to Processes">
<img src="images/processes-iphone-overview-dark.png" width="200" alt="iPhone, dark: This Machine with tiles and rows">
<img src="images/processes-min-list-dark.png" width="180" alt="Minimum 360 by 420, dark: the list">
<img src="images/processes-min-confirm-light.png" width="180" alt="Minimum 360 by 420, light: the Terminate confirmation">

**Screens.**

- **Sidebar** (`NAV-05`, `TYPE-13`): Large Title "Processes", two rows with glyphs (All Processes, carrying the count, and This Machine), named so that the title, the list and the back buttons do not all read "Processes"; the chosen row a tint pill.
- **List** (`LIST-03`): title, Sort (`arrow.up.arrow.down`) and Refresh Every (`timer`) in the bar; a search field; a caption with the count and the interval; rich rows on one inset-grouped card (44 minimum, about 62 with two lines, a 29 tile, 10 point vertical padding, 2 points between the lines), the open process a full-width tint row; a banner above the search field when a reading failed.
- **Inspector**: header (a 44 tile with radius 10, Title 3 name, `PID` and a state chip of Footnote text, 10 by 4 padding); the two action buttons, medium 34 point bordered buttons with a 14 point glyph and a 13 point label, 6 apart, with a 44 point hit area, glyph-only 44 wide when the labels do not fit (`CTRL-05`, `CTRL-03`, `A11Y-01`), and their line; the result card; Usage (CPU, Memory, Virtual Memory, Running Time); Details (User, Command, Executable, monospaced); Related (Parent, Children, each a link).
- **This Machine**: a 2 by 2 grid of tiles (Processor, Memory, Swap, Disks), then rows (Load Average, Network, Machine). The chosen one opens in the third column: core bars, load figures, used, free and total, network rates, machine facts.
- **Alert**: for Terminate and Force Terminate, 270 points wide (`MODAL-09`).
- **Menus**: the Sort By and Refresh Every pull-downs are 250 wide with 44 point rows (`MENU-13`).
- **Details rows**: key column 120 points (the shared 112 wraps `Virtual Memory`, 115 points wide), values Body, commands and paths monospaced 13.
- **Search field**: drawn 36 high, radius 10, with a hit area 44 high; the clear button is 44 by 44 (`A11Y-01`).

**Never changes:** a 50 point bar with an inline Headline title, plain tint bar items, Cancel leading and confirm trailing, 44 point rows with 16 point insets, destructive text never red on a surface where it falls below 4.5:1.

**Flexes:** column widths (sidebar `min(280, max(200, w * 0.286))`, content column `min(340, max(280, w * 0.34))`, the shared value; the Key column stays 120); at 700 to 899 the sidebar hides behind a `sidebar.leading` button and opens over the list with a dim; below 700 the columns become a stack with back buttons.

**Selection rule** (`NAV-02`): the chosen process is always in the list, pinned above the results when it has quit or a search hides it. Following a parent or child chooses it; sorting and searching never change the choice (**Measured**, story 003, 006).

**Colours** (**Measured**, composited over the real surface):

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on grouped | 18.82 | 17.01 |
| Secondary label on grouped / on row | 4.85 / 5.16 | 5.95 / 5.27 |
| Secondary label on the search field | 4.60 | 5.26 |
| Tint text on grouped / on row | 4.99 / 5.57 | 6.01 / 4.92 |
| Red text on grouped / on row | 4.83 / 5.38 | 6.03 / 4.94 |
| White on the selected-row tint fill | 5.57 | 5.31 |
| Tint bar fill on its track (graphic, 3:1) | 4.61 | 3.41 |
| Red glyph on the `Has quit` chip (graphic, 3:1) | 4.22 | 4.55 |
| Label on the chip | 16.44 | 12.84 |
| White bar on its track in the selected tile (graphic, 3:1) | 3.86 | 3.60 |
| Tile glyph on each of nine tiles (white or black, whichever is higher) | all at least 5.08 | all at least 5.06 |
| Disabled button label on its row (disabled, exempt) | 1.73 | 2.41 |
| Row chevron (`label3`) on its row (graphic; Apple's own chevron, **known limit**, not asserted) | 1.73 | 2.41 |
| Worst icon tile against the selected-row fill (graphic; the white ring is gone, **known limit**, not asserted) | 1.01 | 1.05 |

The `Has quit` chip first drew its text in red and measured 4.22:1 in light, below 4.5:1; it now uses the label colour with a red glyph (**Measured**, fixed). The selected tile's bar first used a 35% white track and measured 2.91:1 in light and 2.73:1 in dark against the white bar; the track is now 20% white (**Reviewed**, fixed).

| State | Why |
| --- | --- |
| List | Default: busiest first, count and interval in the caption |
| Reading the Machine | Before the first reading; the sidebar count waits too |
| No Processes | The machine reported none; distinct from No Results |
| No Results | Names the search text so a typo is visible, and says what can be searched |
| No Process Selected | The inspector's empty state, with what to do |
| No CPU yet | The first reading has no CPU; rows say so and sort last |
| Terminate or Force Terminate available | Under the header, with one sentence on what each does |
| Confirmation | One alert per action, with the consequence; Cancel, or Escape, sends nothing |
| Result | A card below the buttons, until another program is chosen |
| Refused: already quit, PID reused | A card with the sentence and "Nothing was stopped." |
| Has quit | Pinned row, chip, dashes for usage, disabled buttons, "That program has quit." |
| Already exited (zombie) | Buttons disabled; only the program that started it can clear it |
| First reading failed | A full-column state with Try Again, not a banner above an empty list |
| Not held | The program stays; buttons disabled; "Choose the program again" |
| Just started, system process, Processes itself | Buttons disabled with the reason; the program can still be read |
| Only Force offered | The system cannot ask a program to quit |
| Reading failed | Banner and caption; the last good values stay |
| Overview first reading | Processor and Network wait for a second reading and say so |
| No load average | "This machine did not report any" |

## Verify

**Self-test (Measured):** 130 checks pass. Defects found by it and fixed on the way: the name-sort test expected the wrong first name; the cap test built the wrong key; the `Has quit` chip text missed 4.5:1 (see above); and, after review, the selected tile's bar missed 3:1 (see below). Several checks compare a product sentence with its literal (the two-readings, did-not-report and not-measured texts and the cannot-ask sentence); they pin the copy, not behaviour. The self-test drives the engine only: it never opens a window.

**Live input:** not driven. Shortcuts exist in the code (Escape on the alert) and were not exercised with real key events.

**Layout (Measured by image):** window 980 by 640, iPhone 393 by 852, landscape 852 by 393, iPad mini 744 by 1133, iPad 13 inch 1032 by 1376, minimum 360 by 420; sheets and alerts are rendered above the column set that owns them.

| Size | Layout | What was checked |
| --- | --- | --- |
| 980 by 640, 1032 by 1376 | Three columns | Rows about 62 high (two lines); names truncate with an ellipsis (`postgres: checkpointer`) only in the list |
| 744 by 1133, 852 by 393 | List and inspector, sidebar behind a button | Sidebar opens over the list with a dim |
| 393 by 852 | One column at a time | Back buttons name the previous screen (list: Processes; inspector: All Processes); chevrons on rows |
| 360 by 420 | One column at a time | List and alert fit; the end buttons fit side by side (they turn glyph-only, 44 wide, when the labels do not fit, **not rendered below 360**) |

## External review

One read-only reviewer (Opus) was told not to read the shipped app. It built the prototype, re-ran the self-test (122 checks at the time, matching this page) and rendered extra states. Its findings and dispositions:

| Finding | Disposition |
| --- | --- |
| The list highlighted the new program with a reused PID as chosen (row compared by PID) | Fixed: compared by PID and observation; the reused-PID image shows the real state; tested |
| Holds leaked: a window never released its last choice, and the "one selection" check passed vacuously; a dropped hold left ending enabled | Fixed: choosing releases the previous hold, a dropped hold disables ending at once, three real checks added |
| Return on the Force alert could force-terminate (destructive confirm bold) | Fixed in the design: Cancel is bold, Force is regular red (`MODAL-12`); the red question is closed. Return itself is untested |
| "Sorting and searching never change the choice" claimed Measured with no check | Fixed: a check added |
| The selected tile's bar failed 3:1 (2.91 light, 2.73 dark); the check was mislabelled | Fixed: track at 20% white, 3.86 and 3.60, labelled correctly |
| Constant-to-literal checks, and the never-Force check could not reach the cannot-ask path | Corrected: the cannot-ask path is now driven; the literal checks are described as copy checks; unmeasured claims marked Not tested |
| First reading failing showed "last reading still shown" above an empty list; This Machine had two banners | Fixed: a full-column first-failure state with Try Again; one banner in the list column |
| A search hid the chosen program while its buttons stayed live | Fixed: the chosen program is pinned above the results; tested |
| A program that quit still showed its last usage | Fixed: dashes in the row and the inspector |
| Zombies were endable; stopped programs only act on continue | Zombie fixed (reason, parent link, story 010); stopped programs recorded as an open question |
| Buttons truncated at 320 and at large text | Fixed: they stack when they do not fit; 320 and large text not rendered |
| Back buttons all named "Processes"; a narrow window opened on the sidebar; no large title on the list | Fixed: the list is "All Processes", a narrow window opens on the list. Large title on the list: accepted, the list keeps an inline title for density (Judgement) |
| Story 004 and decision 011 conflicted under Never; story 001 casing; story 015 status | Fixed: one reading after an ending and on return, casing, constraint stated |
| Subtitle 13 pt instead of Subheadline 15; `ui-value-pair` for CPU and memory | Subtitle fixed to 15; value pair left to the port (Judgement) |
| Memory in decimal units | Open: recorded under Known limits |
| Loading uses an empty-state, not a spinner (`FEED-13`) | Accepted for the prototype (a static render cannot draw a spinner); required at the port |
| Just-started program later says "no longer holds it" though it never was held; system-process copy says "did not let" before trying; parent matched by PID | Open: recorded under Known limits |
| Sidebar overlay closes only by the dim; zombie pink tile; Related and None states not imaged; one appearance per state | Open: recorded under Known limits |
| Text sizes at LAYOUT-12 minimum 320 by 240 against this vault's 360 by 420 | Open: the NFR stays at 360 by 420 and is a product choice for the owner |

## Consistency pass: component sizes

The shared component size spec was applied to this app, with the user's decisions D1 to D6. Evidence label: **Measured** by the self-test and the renders; the viewing is **Judgement**.

| Finding | Disposition |
| --- | --- |
| The header tile was 56 and the two Terminate buttons were 50 high with 12 radius and a 17 semibold glyph, large for an inspector | Fixed: tile 44 (radius 10); Terminate and Force Terminate are the shared `ActionBar`: 34 drawn, radius 8, 14 glyph, 13 regular label, 6 apart, 44 hit area, glyph-only 44 wide when the labels do not fit |
| Process rows were 56 high with 8 padding and 1 point between lines | Fixed: 44 minimum, 10 vertical padding, 2 between lines (a two-line row is about 62) |
| Alert 300 wide, menu 220, key column 136, sidebar glyph at the default size, tile radius 22 percent of size, clear button 36 by 36, status chip 12 glyph and 3 padding | Fixed: 270, 250, 120 (112 in the spec; `Virtual Memory` wraps at 112), 17 point glyph, radius 6 or 10, 44 by 44 with the field hit area 44 high, 13 glyph and 4 padding |
| Columns: sidebar 190 to 240, list 300 to 360 | Sidebar now `min(280, max(200, w * 0.286))` as the spec. The list had deviated to `min(360, max(300, w * 0.36))`; superseded by the final pass below (shared 280 to 340) |
| The selected row drew a 1.5 point white ring round its icon tile for contrast | Removed (D1). The tile now sits on the selection fill as in Apple's Settings; the contrast is a known limit below |
| **Final consistency pass:** content column `min(340, max(280, w * 0.34))` (LAYOUT-10, LAYOUT-13), no ring on selected-row tiles | Fixed: the list moved from 300 to 360 to the shared 280 to 340 (333 at the 980 default: `0.34 * 980`). Rows stay single-line (name and `PID · user` `lineLimit(1)`); every visible row of the 980 window reads whole; `postgres: checkpointer` truncates in the 1032 iPad list (single-line tail truncation, accepted; the inspector shows the whole name). The tile ring was already gone (D1), nothing to remove. Key column stays 120. Self-test: the column check now asserts 280 to 340; all pass. Images: all 30 re-rendered from the committed Swift (recipe first proved byte for byte on the 30 before the change); 19 changed, the 11 stack-layout images (phone, minimum, mini) do not use the content width and are identical |
| Segmented control and switch | This app has neither, so those rules did not apply |
| Self-test | The new column-width check passes; 131 checks, all pass |
| Images | All 30 re-rendered; nothing clips or overlaps in the views checked. Truncation of `postgres: checkpointer` in the list is by design. No render goes below 360 wide, so the glyph-only action bar was not drawn |

## Handoff specs

- **Layout:** `ui-split-view` with `sidebar`, `content` and `detail` slots; one column below 700; the sidebar behind a button at 700 to 899.
- **Platform controls to use:** `ui-list variant="sidebar"` and `insetGrouped`, `ui-row` with `icon` and `icon-color` for tiles, `ui-section`, `ui-empty-state`, `ui-banner`, `ui-alert`, a pull-down menu, `ui-search-field`. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `.searchable`, `.alert`, `Menu`.
- **Keyboard and assistive technology (Judgement, untested):** Return confirms and Escape cancels the alert; arrow keys move through the list; Return opens the chosen row; focus goes to Cancel when the alert opens and returns to the button when it closes; each row reads name, PID, user, CPU and memory; the disabled buttons announce their reason; the result card is announced when it appears; Dynamic Type must be adopted and the columns collapse earlier at large sizes.
- **Updating a live list:** the chosen row keeps its place and focus across readings; rows reorder only when the sort key changes; the tie-break by lower PID keeps equal rows still.
- **UIKit mapping:** `NavBar` to `UINavigationBar`; the sidebar to a collection list in the sidebar appearance; `Section_` and `Row` to inset-grouped cells; `AlertView` to `UIAlertController`; `PullDown` to `UIMenu` with a checked state; `UsageBar` to `UIProgressView`.

## Known limits and decisions needed

- **Refresh Never:** the design has no way to read once by hand. Open question in the index.
- **A just-started program:** it cannot be ended until the next reading, and the person must choose it again. Open question.
- **CPU above 100%:** `128.0%` is a percentage of one core and is shown without the core count. Open question.
- **Disabled buttons:** the disabled label is 1.73:1 in light and 2.41:1 in dark. Disabled controls are exempt from WCAG contrast, but the buttons are hard to read; the reason beside them is 4.85:1. Open question.
- **Return on the alerts:** Cancel is drawn bold on the Force alert and Escape cancels, but Return was not tested; live focus and the default button must be built at the port (`MODAL-12`, `MODAL-13`).
- **Long lists:** the render shows 15 processes; behaviour with hundreds (scroll position across readings, jump to the chosen row) is not designed or tested.
- **No grouping or filtering of system processes, and no Copy or Reveal** in the inspector. Open questions.
- **Zombies and stopped programs:** a zombie is not endable; a stopped program receives Terminate only when it continues. The second is not designed. Open question.
- **Parent by PID:** the parent is found by PID alone, so a reused parent PID would show an unrelated program; not designed.
- **Closing the sidebar overlay** is only by tapping the dim in the prototype; it needs a button and Escape.
- **Memory units** are decimal (GB of 10^9), so a 16 GB machine reads "16.0 GB"; whether to use binary units is unsettled.
- **Hashed tile colours** carry no meaning; the zombie's pink "?" tile can read as an error.
- **The related image** does not show the Related section (it is below the fold in a static render), and the `None` and `Not running` parent states were not rendered.
- **Image appearances:** each state has one appearance in this vault, unlike the Skills vault.
- **Sample data:** the numbers are invented, so no claim about real machines follows from the images.
- **Standard-control contrast (D1):** the row chevron is `label3` on the row, 1.73:1 in light and 2.41:1 in dark, under the 3:1 for a meaningful graphic; the icon tile of the selected row has no ring (also after the final pass) and the worst tile reaches only 1.01:1 (light) and 1.05:1 (dark) against the selection fill. These are how Apple's own controls look; the app does not add strokes or darker fills, and the self-test prints them as `MEASURED KNOWN-LIMIT`, never as a pass.
- **Open accessibility and keyboard work:** none of it is tested live.

## Related

- Story: [See what is running](../stories/001-see-whats-running.md)
- Story: [Find a process](../stories/002-find-a-process.md)
- Story: [Sort the list](../stories/003-sort-the-list.md)
- Story: [Choose how often to refresh](../stories/004-choose-how-often-to-refresh.md)
- Story: [Inspect a process](../stories/005-inspect-a-process.md)
- Story: [Follow a program's parent and children](../stories/006-follow-parent-and-children.md)
- Story: [Ask a program to quit](../stories/007-ask-a-program-to-quit.md)
- Story: [Force a program to stop](../stories/008-force-a-program-to-stop.md)
- Story: [End only the program I chose](../stories/009-end-only-the-program-you-chose.md)
- Story: [Understand why a program cannot be ended](../stories/010-understand-why-a-program-cannot-be-ended.md)
- Story: [See how busy the machine is](../stories/011-see-how-busy-the-machine-is.md)
- Story: [See each part of the machine](../stories/012-see-each-part-of-the-machine.md)
- Story: [Keep working when a reading fails](../stories/013-keep-working-when-a-reading-fails.md)
- Story: [Use a narrow window](../stories/014-use-a-narrow-window.md)
- Story: [Agents do not see or end processes](../stories/015-agents-cannot-end-programs.md)
- Story: [Remember my view settings](../stories/016-remember-my-view-settings.md)
- Decision: [Give agents no access to processes](../decisions/001-no-agent-access-to-processes.md)
- Decision: [Two ways to end a program, and never silently the stronger one](../decisions/002-two-ways-to-end-never-silently-escalated.md)
- Decision: [Confirm every ending, and say what it does](../decisions/003-confirm-every-ending.md)
- Decision: [Hold the exact program, not its number](../decisions/004-hold-the-exact-program.md)
- Decision: [Say why ending is unavailable instead of hiding it](../decisions/005-say-why-ending-is-unavailable.md)
- Decision: [Sidebar, list and inspector: three columns that collapse to a stack](../decisions/006-three-columns-that-collapse-to-a-stack.md)
- Decision: [Busiest first, ties by lower PID](../decisions/007-busiest-first-ties-by-lower-pid.md)
- Decision: [Start every window the same way](../decisions/008-start-every-window-the-same-way.md)
- Decision: [Keep the last good reading when a reading fails](../decisions/009-keep-the-last-good-reading.md)
- Decision: [Stop reading when the window is put away](../decisions/010-stop-reading-when-put-away.md)
- Decision: [Report the result of an ending in the inspector, not in an alert](../decisions/011-report-results-in-the-inspector.md)
- Decision: [Put Terminate and Force Terminate under the inspector's header](../decisions/012-actions-sit-under-the-header.md)
