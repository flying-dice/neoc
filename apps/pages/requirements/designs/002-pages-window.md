---
type: design
---

# Pages window

Design handover for the Pages window. The working prototype is [prototype/Pages.swift](../prototype/Pages.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through the swift-prototypes `capture.sh` and a small loop over the same binary); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Pages --selftest`, 171 checks, all passing; standard-control contrast limits are printed as `MEASURED KNOWN-LIMIT` lines, not asserted) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; rule IDs are cited where a rule decided something. Its colours are the tokens in `tokens.css`, written out in the Swift.
2. The vault's stories, decisions and index. The product facts came from a research brief about the current app, which this design did not read or compare against.
3. The structure and several components follow the [Skills window](../../../skills/requirements/designs/002-skills-window.md), which this design adapts: the three-tier split view, the navigation bar, inset-grouped sections, the sheet, the alert and the discard popover.
4. Apple's guidance, fetched with Sosumi: [Split views](https://developer.apple.com/design/human-interface-guidelines/split-views), [Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars), [Toggles](https://developer.apple.com/design/human-interface-guidelines/toggles), [Alerts](https://developer.apple.com/design/human-interface-guidelines/alerts), [Action sheets](https://developer.apple.com/design/human-interface-guidelines/action-sheets), [Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets).

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering, **and live-window input: no window was opened and no key or pointer event was sent.** The prototype is a macOS app: text is set at the ramp's point sizes in the system font (the vos font, Inter, is not used). In `--render`, text fields, scroll views and spinners are static stand-ins because `ImageRenderer` cannot draw AppKit controls, so images show layout, not live editing; the switch, sheet, alert, popover and action sheet are drawn by the prototype so they render. Docker, the server, the disk and the machine's name are simulated by the engine; nothing is served and no address is opened in the render. Treat this as a well-checked proposal.

## Discover

**Objective** (from the [index](../index.md)): let a person say "serve this folder" and trust that it is served, and see plainly when it is not.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening Pages | See whether sites are being served | [See what the server is doing](../stories/001-see-what-the-server-is-doing.md) |
| Someone with sites | Tell them apart and reach each | [Browse sites](../stories/002-browse-sites.md), [Open a site's address](../stories/003-open-a-sites-address.md) |
| Someone with many sites | Narrow the list | [Find a site](../stories/014-find-a-site.md) |
| Someone publishing a folder | Add and change a site | [Add a site](../stories/004-add-a-site.md), [Edit a site](../stories/005-edit-a-site.md) |
| Someone pausing a site | Switch it off and on | [Turn a site on or off](../stories/006-turn-a-site-on-or-off.md) |
| Someone retiring a site | Remove it safely | [Remove a site](../stories/007-remove-a-site.md) |
| Someone who backs out | Not lose typing by accident | [Keep or discard unsaved changes](../stories/008-keep-or-discard-unsaved-changes.md) |
| Someone whose site does not answer | See why and try again | [Fix a server that is not serving](../stories/009-fix-a-server-that-is-not-serving.md), [Know when a folder is missing](../stories/010-know-when-a-folder-is-missing.md) |
| Someone with hostnames | Choose the shared port | [Set the port for hostnames](../stories/011-set-the-port-for-hostnames.md) |
| Someone with another Docker | See and change it | [Choose which Docker](../stories/012-choose-which-docker.md) |
| Someone debugging | Read the log | [Read the server's log](../stories/013-read-the-servers-log.md) |
| Anyone hit by a failure | Retry | [Recover from a failed load](../stories/015-recover-from-a-failed-load.md) |

**Context:** a VOS window from 360 by 420 up, light and dark, pointer, touch and keyboard (Judgement). **Constraints:** the server state and Docker are outside the window's control; one action, Try Again, is all the window can offer for a broken server.

## Define

Principles (Judgement):

1. The server's state is always in view, in words first and colour second ([decision](../decisions/006-say-what-is-wrong-and-offer-try-again.md)).
2. Browse in a list, read one site beside it, change it in a sheet ([decision](../decisions/005-sidebar-sites-and-one-site.md)).
3. A site is only "served" when it is; say "Not served yet" or why, never a bare switch.
4. An error is one sentence under the form, with the field marked ([decision](../decisions/011-field-errors-sit-under-the-form.md)).
5. Docker being down never hides the person's configuration ([decision](../decisions/012-docker-unreachable-never-hides-sites.md)).
6. Fewer columns at narrower widths, never fewer functions.

| Criterion | Tied to | Result |
| --- | --- | --- |
| Status label for every state, singular and plural, warnings and their fallbacks | Story 001, 009 | **Measured**, 20 checks |
| Sorting, addresses with and without port 80, a blank search | Stories 002, 003 | **Measured**, 5 |
| Add: blanks gate the button, port as typed, each refusal by field, normalisation, limits, missing folder, remote Docker, in-flight, resolved paths, removed site | Story 004 | **Measured**, 35 |
| Edit: clean until changed, own port and hostnames never clash, no change to on/off | Story 005 | **Measured**, 8 |
| Toggle: the last site off removes the server, none while in flight | Story 006 | **Measured**, 6 |
| Remove: keeps the folder, closes the detail, blocked in flight | Story 007 | **Measured**, 5 |
| Discard asks only when changed | Story 008 | **Measured**, 5 |
| Try Again, also with Docker down and answering | Story 009 | **Measured**, 3 |
| Missing folder and file, not marked when off, not checked on another Docker | Story 010 | **Measured**, 5 |
| Shared port: validation, refusal by name, save, revert | Story 011 | **Measured**, 9 |
| Docker: connect validation, back to this machine, down keeps sites | Story 012 | **Measured**, 7 |
| Log, load failure | Stories 013, 015 | **Measured**, 4 |
| Search by name, folder, hostname; a search closes a hidden open site | Story 014 | **Measured**, 3 |
| Agents: list (id, served, rebuilding), add (every refusal sentence), remove, duplicates | Stories 016 to 018 | **Measured**, 16 |
| Text at least 4.5:1 and graphics at least 3:1 on the surface each sits on, both appearances | Accessibility NFR | **Measured**, 42 (table below; the on-selected-row ratios are printed, not required) |
| Row at least 44, switch target 51 by 44, inset 16, bar 50 | `LAYOUT-03/04`, accessibility NFR | **Judgement** (constants in the code, checked by eye in the images) |
| Every control reachable by keyboard; announcements; the shortcuts | Accessibility NFR | **Not tested** |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | Three tabs in one window; a sidebar with sections; a sidebar, list and detail | The brief's window has three tabs and no depth. A site has more to show than a row holds. The sidebar and list and detail version was built and rendered; the tabs were only reasoned about. | Sidebar, sites and one site ([decision](../decisions/005-sidebar-sites-and-one-site.md)); open question |
| Where the status lives | Above the tabs; in the sidebar; a toolbar item | In the sidebar it is visible beside every section on a wide window and is the first screen on a narrow one. The warning needs room, so it is a separate banner across the content columns. | Status card in the sidebar, banner above the content |
| The row | Name and folder; plus addresses; plus the state | The addresses are the point of a site, but only when it is served; otherwise the state says why. One line each keeps every row at three lines. | Name, folder, then the addresses, "Off", "Not served yet" or the reason |
| The switch | A platform toggle; a drawn one that also renders | `Toggle` does not render in `ImageRenderer`. The drawn switch is 51 by 31 inside a 51 by 44 point target, in iPadOS system green when on and plain grey when off, with no outline and the thumb's normal shadow, centred vertically in its row and ending 16 points from the row's edge (`CTRL-07`, `CTRL-08`); it is replaced by a spinner while working. | Drawn here; use the platform toggle at the port |
| Add and edit | Inline fields in the detail; a sheet | Apple: a short task with required fields suits a form sheet (`MODAL-18`). | Sheet, one form for both |
| Where Remove lives | In the edit sheet; at the foot of the detail | The sheet is for changing; a destructive item belongs apart in its own section with its consequence as the footer. | Foot of the detail, asks first |
| Warnings | A toast; an alert; a banner | The state persists until fixed and has an action, so a banner. | Banner with one button |
| Narrow widths | Always three columns; hide the sidebar; stack | Skills used the same breakpoints and an earlier render showed names truncating at 834. | Three columns at 900 or more, sidebar behind a button from 700, stack below |
| Settings and Log | Sheets; sections | Both are a place to go back to, and the log needs width. | Sections that fill the content columns |

## The design

<img src="images/pages-window-light.png" width="720" alt="Pages at 980 by 640, light: the sidebar with the server status and Sites, Settings and Log; the list of nine sites with switches; Docs open with its switch, two address buttons, its details and Remove Site">
<img src="images/pages-window-dark.png" width="720" alt="The same window, dark">

<img src="images/pages-window-stopped-light.png" width="520" alt="The server is not running: a warning banner above the content with the reason and Try Again; the status card is red">
<img src="images/pages-window-missing-dark.png" width="520" alt="Portfolio selected, dark: its folder is missing, so its row and its switch carry a warning triangle and its detail explains in red that it is not served">
<img src="images/pages-window-add-port-light.png" width="520" alt="New Site sheet with the port typed as 80a: the Port field is red with a glyph and one sentence under the form says the port is a number from 1 to 65535, like 8081">
<img src="images/pages-window-add-folder-light.png" width="520" alt="New Site sheet after Add was refused: the folder is marked and the footer says the folder is not there">
<img src="images/pages-window-discard-light.png" width="520" alt="Edit Site with a changed name: a popover under Cancel says you have unsaved changes and offers Discard Changes in red">
<img src="images/pages-window-remove-light.png" width="520" alt="The Remove alert: Cancel leads, Remove is red and trails">
<img src="images/pages-window-settings-error-light.png" width="520" alt="Settings with the port typed as 8081, which is Blog's own port: the field is red and the footer says so; Save is dim, Revert available">
<img src="images/pages-window-settings-remote-dark.png" width="520" alt="Settings connected to another Docker, dark: the Connected to row shows the address and Use This Machine is offered">
<img src="images/pages-window-log-dark.png" width="520" alt="The Log section, dark: the end of the server's log in a monospaced card">
<img src="images/pages-window-logfail-light.png" width="520" alt="The log with a failed read: a banner with Retry above the last text">
<img src="images/pages-window-dockerdown-light.png" width="520" alt="Docker not reachable: a banner offers Try Again, the sites stay, and the status says Not running">
<img src="images/pages-window-working-light.png" width="520" alt="A change in flight: a spinner in the status card, the open site's switch and the row; every other switch and Add are dim">
<img src="images/pages-window-empty-light.png" width="520" alt="No sites: the status says No sites yet and the list explains and offers Add Site">

<img src="images/pages-ipad-11-dark.png" width="260" alt="iPad 11 inch portrait, dark: the sidebar is behind a button; the list and the open site share the width">
<img src="images/pages-ipad-mini-sidebar-light.png" width="260" alt="iPad mini with the sidebar shown over the list and a dim">
<img src="images/pages-iphone-rebuilding-dark.png" width="200" alt="iPhone: the first screen of the stack, dark, with the status Restarting and a spinner">
<img src="images/pages-iphone-stopped-light.png" width="200" alt="iPhone: the sites list with the not running banner above it and a back button to Pages">
<img src="images/pages-iphone-edit-dark.png" width="200" alt="iPhone: the edit sheet, dark">
<img src="images/pages-iphone-add-folder-light.png" width="200" alt="iPhone: the new site sheet with the folder refused">
<img src="images/pages-iphone-landscape-dark.png" width="360" alt="iPhone landscape, dark: the list and the open site side by side with a sidebar button">
<img src="images/pages-min-light.png" width="200" alt="The minimum 360 by 420, light: the open site, scrolling">
<img src="images/pages-min-add-hostname-light.png" width="200" alt="The minimum, new site sheet: a hostname with an underscore is refused with a three-line sentence">

More states, each in light and dark (replace `light` with `dark`): [edit sheet](images/pages-window-edit-light.png) and the same refusals [shared port](images/pages-window-add-shared-light.png), [hostname taken](images/pages-window-add-hostclash-light.png), [no way to reach it](images/pages-window-add-nothing-light.png), [no log](images/pages-window-nolog-light.png), [Docker down on Log](images/pages-window-dockerdown-log-light.png), [restarting](images/pages-window-restarting-light.png), [older settings](images/pages-window-stale-light.png), [every site off](images/pages-window-alloff-light.png), [no results](images/pages-window-search-none-light.png), [Settings](images/pages-window-settings-light.png), [add sheet](images/pages-window-add-light.png).

**Screens.**

- **Sidebar** (`NAV-05`, `TYPE-13`): Large Title "Pages"; the status card (dot or spinner, label, which Docker); Sites with a count, Settings and Log. A chevron on each row at narrow widths.
- **Sites list** (`LIST-03`): title "Sites"; Add (`plus`) trails and is dim while a change is in flight; search; a count; three-line rows on one inset-grouped card with a switch in each; the open site is a full-width tint row. A warning triangle follows the name of an enabled site whose folder is missing.
- **Site** (detail): Edit in the bar; a section with "Serve this site" and a switch, whose footer says whether it is served; Addresses, each a row that opens it; Details (folder, port, hostnames as chips); a section holding Remove Site, whose footer says the folder is not touched.
- **Settings**: Hostnames (Port, Save, Revert; the footer is the hint or the error), Docker (Connected to; an Address field; Connect; Use This Machine when not on this machine; the footer explains the container).
- **Log**: the end of the log in a monospaced card, or one empty or error state.
- **Sheet, alert, popover, action sheet**: as in Develop.

**Never changes:** a 50 pt bar with an inline Headline title and plain tint items (`NAV-07`, `NAV-10`), Cancel leading and the confirming action trailing (`NAV-11`), 44 pt rows with 16 pt insets, one-sentence errors as footers, destructive items red and last, status shown in words.

**Flexes:** column widths (sidebar 280 and content 333.2 at 980: sidebar `min(280, max(200, w * 0.286))`, content the shared `min(340, max(280, w * 0.34))`, 280 at 500 and 340 from 1000 up); from 700 to 899 the sidebar hides behind a `sidebar.leading` button and opens over the content with a dim; below 700 the columns become a stack with back buttons ("‹ Pages", "‹ Sites"). Settings and Log use the content and detail columns together, with a measure of 640 points.

**Selection rule** (`NAV-02`): the open site is always in the list. Removing it closes its detail; adding a site clears any search that would hide it.

**Colours** (**Measured**, composited over the real surface):

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on grouped | 18.82 | 17.01 |
| Secondary label on grouped / row | 4.85 / 5.16 | 5.95 / 5.27 |
| Secondary label on the search field | 4.60 | 5.26 |
| Tint text on grouped / row | 4.99 / 5.57 | 6.01 / 4.92 |
| Red text on row / grouped | 5.38 / 4.83 | 4.94 / 6.03 |
| White on the selected-row tint fill | 5.57 | 5.31 |
| Status dot: green / amber / red / idle on the card | 4.40 / 5.28 / 5.38 / 5.16 | 6.89 / 6.78 / 4.94 / 5.27 |
| Warning triangle on row | 5.28 | 6.78 |
| Switch on-track (system green) on the row, measured known limit | 2.22 | 6.89 |
| White thumb on the green track, measured known limit | 2.22 | 2.02 |
| Switch off-track on the row, measured known limit | 1.27 | 1.52 |
| Chevron (label3) on the row, measured known limit | 1.73 | 2.41 |

| State | Why |
| --- | --- |
| No sites yet | The only state with nothing to list; the status says it too and the list offers Add Site |
| Every site off / Nothing to serve | Different causes with different fixes, so different words |
| Serving N sites | Counts only sites that are on and have a folder |
| Not served yet | A site that is on while the server is not (rebuilding, stale, down): never shown as served |
| Folder missing | A triangle on the site, the reason on its row, and a red explanation in its detail |
| Restarting / Turning off | A spinner; every switch, Add, Edit, Remove Site, Save and Connect are dim, so no second change can start |
| Older settings, Restarting, Not running | A banner with the reason and Try Again |
| Docker not reachable | A banner with Try Again; sites remain; Log explains |
| Add refused | The sheet stays open with what was typed; one sentence and the field marked |
| Discard | Popover under Cancel at regular width; action sheet with Keep Editing when compact |
| Remove | An alert; the only confirmation in the window |
| Load failed | A reason and Try Again, because a host that did not answer is not something the person can fix |

## Verify

**Self-test (Measured):** 171 checks pass. Run it after every change. Defects found while building: the first draft of the hostname length test used a name shorter than the limit; the navigation bar of a section with no bar items drew its title at the top edge rather than centred (found in the render, fixed); the first thumb-on-track check failed at 2.02:1 in dark and is now reported as a measured limit, not a pass. After the component-size pass the on-track check is also a measured limit, and two checks on the column widths were added (still 171).

**Live input:** **not driven.** Shortcuts exist in the code (Escape, Return, ⌘N, ⌘E) and were not exercised with real key events; no window was opened.

**Layout (looked at, not measured):** window 980 by 640, iPhone 393 by 852, landscape 852 by 393, iPad mini 744 by 1133, iPad 11 inch 834 by 1194, iPad 13 inch 1032 by 1376, minimum 360 by 420, light and dark; forms, dialogs and banners rendered over the screen that owns them. 202 images; every one embedded here was viewed, and a sample of the linked ones.

**Component-size pass (shared spec; Measured by the self-test where asserted, else by the render):** after it all 202 images were re-rendered from the changed Swift with the keys, size and appearance each file name states; the recipe was first proved by rendering the 202 images from the Swift as committed and getting every file byte for byte. The main window in light and dark, the New Site sheet, the Remove alert, the minimum-size sheet and a phone list were viewed again; nothing clips, wraps or overlaps. Sizes now: rows 44 minimum with 10 point vertical padding and a 2 point line gap (`LAYOUT-03`); sidebar glyph 17 in a 24 frame; large title 12 below; search field 36 drawn with a 44 hit (field inset by -4, clear button 44 by 44); form label column 96; switch ends 16 from the edge, not 8; log line gap 2; settings section gap 24; alert 270 wide (`MODAL-09`; the action-sheet popover stays 280); sidebar 280 wide at 980; the system-green switch with no outline. Not applicable here: segmented control, action bar, icon tiles, header tile (the app has none).

**Finding, earlier pass:** the then-shared 300 pt content column truncated the row address lines. Disposition: superseded by the final pass below. The earlier darker switch green and its outline-free off track were contrast aids; D1 replaced the green with system green and moved the ratios to Known limits.

**Final consistency pass:** the content column is now the shared `min(340, max(280, w * 0.34))` (user-approved decision 1; Pages had deviated to `min(330, max(240, w * 0.32))`), 333.2 at 980. The self-test pins 333.2 at 980 and 280 and 340 at the limits (171 checks, all pass). Rows keep addresses on one line at every size rendered; no row needed changing. Pages has no icon tiles and no ring or outline on any selected-row element, so decision 2 changed nothing here and adds no contrast lines. All 202 images were re-rendered from the committed Swift into `designs/images/` (the recipe was first proved by reproducing all 202 committed images byte for byte from the previous Swift); 40 differ, the rest are byte-identical because the new width changes nothing at their sizes. Viewed after: main window light and dark, the New Site sheet, the minimum size and a phone list; nothing clips, wraps or overlaps.

## External review

One read-only reviewer (Opus) was told not to read the shipped app, to build and run the prototype's self-test and renders, and to look at the images. It re-rendered 13 images and found 11 byte-identical (the other 2 differed only because this page did not record the `--keys`; they are listed below). It confirmed the 161 checks and the contrast table (recomputing four values by hand), and that no banner clips at 360 by 420. Its findings, the self-test is now 171 checks:

| Finding | Disposition |
| --- | --- |
| High: a site showed as served while the server was being rebuilt; every site said "Not served yet" with older settings; a crash loop was labelled like a rebuild | Fixed, tested: a site is Not served yet during a rebuild, a crash loop reads "Keeps restarting", and agents see per-site `served` and a `rebuilding` server state. With older settings the row still says "Not served yet" (accepted: the page cannot tell which sites the old configuration still serves). |
| High: only switches and Add were blocked in flight; Edit, Remove, Save, Connect and Use This Machine could start a second rebuild | Fixed, tested: all are unavailable while a change is in flight. The window still shows the reason only through the status (open question: queue instead, and what an agent's call gets). |
| High: the API could not support the window (no remove by id, no id from add, no per-site served flag, no rebuilding state, `port: 0` listed but refused on add) | Fixed in the proposal and the prototype: `id` and `served` on every site, `add_site` returns `id`, `remove_site` takes `id` or `name`, `rebuilding` state, `0` means none on add. |
| High: Docker down was a dead end on this machine (banner pointed at Settings, which only connects elsewhere; Use This Machine did not clear it; "applied once Docker is back" with no way to detect it) | Fixed, tested: the banner offers Try Again; Try Again or Use This Machine recovers when Docker answers and applies the kept changes. Detecting Docker returning by itself stays an open question. |
| High: the privacy NFR said the window warns; the handover said it does not | Corrected: the NFR now says it is undecided and the design does not warn. |
| Medium: the status was hidden from 700 to 899 points | Fixed: a one-line status above the content when the sidebar is hidden. |
| Medium: a search could hide the open site (`NAV-02`) | Fixed, tested: the open site closes when a search hides it. |
| Medium: a failed load still showed the last sites and a green status | Open: listed under Known limits. |
| Medium: two banners at once (older settings plus a failed log read) | Fixed: the log's banner shows only when no other banner does. |
| Medium: `/.` and `/Users/..` bypassed the disk-root rule; hostname limits quoted the wrong sentence; 100 sites marked Name red on a blank sheet; saving an edit to an agent-removed site re-added it | Fixed, tested: the path is resolved before checking, each hostname limit has its own sentence, Add Site does not open at 100, and a removed site is refused. |
| Medium: a refused folder stays refused until its text changes; switching Docker says nothing about the old container; "unsaved changes" compares raw text | Open: recorded under Known limits. |
| Medium: green switch track on the selected row 1.27:1 light, 2.63:1 dark; clear-search 44 by 36; amber and red indistinguishable in light | Clear-search fixed (44 by 44); amber darkened to a distinct brown-amber (still 4.5:1 or more); the green-on-selected-row ratios are now printed by the self-test and recorded as a limit. |
| Medium: "Measured by image" was not a defined label, and images did not record their keys | Corrected: sizes are constants read from the code and checked by eye (Judgement); the keys for each image are listed below. |
| Low: platform controls for a folder chooser, sheet detents, label rows, Copy Address, a popover arrow | Accepted for the prototype; listed under Known limits for the port. |
| Low: banner button wording, "a folder of this machine", "has not picked it up yet", "Each opens in your browser" on a missing folder, a wrong rule ID, Settings values not aligned | Fixed. |
| Low: Escape bound twice while the discard popover is open; `added: true` always true; hostname array items re-split; story 004 left out some limits | Escape and added: open (Known limits); stories 004 and 009 now list the limits and the Docker banner. |
| Final consistency pass: the content column deviated from the shared spec (330/240/0.32 against the then-shared 300) | Fixed: now `min(340, max(280, w * 0.34))`, 333.2 at 980; no selected-row ring existed in this app, so none removed. |

**Keys behind each image** (the loop is the same binary; `many` is nine sample sites): window and device images `many,select:Docs`; `list` `many,col:content`; `root` `many,col:sidebar`; `stale` adds `stale`; `stopped` `stopped`; `restarting` `select:Blog,restarting`; `rebuilding` `col:sidebar,rebuilding`; `working` `select:Docs,working:Docs,rebuilding`; `missing` `select:Portfolio`; sheets `add`, `add-error:<port|folder-missing|nothing|hostname|shared|clash|host-clash>`, `select:Blog,edit`; `discard` `select:Blog,discard`; `remove` `select:Blog,remove`; Settings `section:settings`, `settings-error`, `section:settings,remote`; Log `section:log`, `section:log,nolog`, `section:log,logfail`, `section:log,dockerdown`; `dockerdown` `select:Docs,dockerdown`; `empty` `empty`; `alloff` `alloff,select:Blog`; `search-none` `search:zzz`; `loadfail` `loadfail,col:content`; `ipad-mini-sidebar` `many,select:Docs,sidebar`.

## Handoff specs

- **Layout:** a split view with `sidebar`, `content` and `detail` slots (`LAYOUT-13`); one column below 700; the sidebar behind a button from 700 to 899.
- **Platform controls to use:** `ui-list variant="sidebar"` and `insetGrouped`, `ui-row`, `ui-section` with `footer-tone="error"`, `ui-toggle`, `ui-empty-state`, `ui-banner` with an action, `ui-alert`, `ui-action-sheet` (a popover at regular width), `ui-search-field`, a form sheet. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `Toggle`, `.searchable`, `.alert`, `.confirmationDialog`, `.sheet`.
- **Keyboard and assistive technology (Judgement, untested):** Return adds or saves in the sheet; Escape cancels and means Keep Editing in the discard popover; ⌘N adds a site; ⌘E edits; arrow keys move through the sidebar, list and rows; focus goes to the first field when the sheet opens and returns to its row when it closes; the status label and each change's result are announced; each error is the field's description; the switch reads its site's name and On or Off; a refused Add moves focus to the marked field.
- **Editing fields:** name, folder and hostnames are identifiers, so no auto-capitalisation or correction (`FORM-10`); the port offers a number pad on touch.
- **Opening an address:** each address opens over `http` in the browser; the window does not check that the name resolves.
- **UIKit mapping:** `NavBar` to `UINavigationBar`; `Switch` to `UISwitch`; `SiteSheet` to a form sheet; `AlertView` and `ActionSheet` to `UIAlertController`; `ProblemBanner` to the kit's banner with an action; `StatusCard` to a list header.

## Known limits and decisions needed

- **Structure:** the owner has not chosen between this layout and the brief's three tabs. Recorded as an open question.
- **Folder checks on another Docker:** none; a wrong path is silent.
- **Hostnames and DNS:** nothing tells the person whether a hostname resolves.
- **No warning about exposure:** plain HTTP, no access control; the window does not say so.
- **Standard controls drawn as Apple draws them (decision D1: no outline, darker fill or extra stroke added for contrast).** The self-test prints these as `MEASURED KNOWN-LIMIT` lines and does not assert them. Switch on-track (system green) on the row 2.22:1 light, 6.89:1 dark; off-track 1.27:1 light, 1.52:1 dark (the row's words say "Off", so colour is not the only signal); white thumb on the green track 2.22:1 light, 2.02:1 dark; chevron (label3) 1.73:1 light, 2.41:1 dark. Each is below the 3:1 that `COLOR-16` asks for graphics, as Apple's own control is. The status dot and warning triangle keep their darker status colours: they are not standard controls.
- **Content column (resolved):** it is the shared `min(340, max(280, w * 0.34))`; the earlier deviation to `min(330, max(240, w * 0.32))` is retired.
- **Machine name:** addresses use a placeholder, `studio.local`; the real name's source is undecided.
- **Open accessibility and keyboard work:** specified under Handoff specs; none is tested live.
- **Text sizes:** Dynamic Type was not tested; at larger sizes the columns will need to collapse earlier.
- **Failed load:** the last sites and a green status remain visible behind the failure state.
- **Refusals and Docker switches:** a refused folder stays refused until its text changes (it cannot be retried once the folder exists); switching Docker does not say what happens to the old container; "unsaved changes" compares raw text, so `/blog/` against `/blog` counts as a change.
- **Older settings:** every enabled site reads "Not served yet", though the old server may still serve most of them.
- **Selected row:** the green switch track on the blue selected row is 2.51:1 in light and 2.63:1 in dark (measured known limit, no outline added).
- **Platform controls the port should use:** a folder chooser (`.fileImporter`) instead of typed paths, sheet detents on iPhone, `LabeledContent` rows, a Copy Address menu, a popover arrow, `Toggle`.
- **Keyboard:** Escape is bound by both the sheet and the discard popover while the popover is open; the port must resolve the order.
- **Row text:** at 980 the addresses of a site with several hostnames truncate in the row (`blog.ho…`); the full list is in the detail.

## Related

- Story: [See what the server is doing](../stories/001-see-what-the-server-is-doing.md)
- Story: [Browse sites](../stories/002-browse-sites.md)
- Story: [Open a site's address](../stories/003-open-a-sites-address.md)
- Story: [Add a site](../stories/004-add-a-site.md)
- Story: [Edit a site](../stories/005-edit-a-site.md)
- Story: [Turn a site on or off](../stories/006-turn-a-site-on-or-off.md)
- Story: [Remove a site](../stories/007-remove-a-site.md)
- Story: [Keep or discard unsaved changes](../stories/008-keep-or-discard-unsaved-changes.md)
- Story: [Fix a server that is not serving](../stories/009-fix-a-server-that-is-not-serving.md)
- Story: [Know when a folder is missing](../stories/010-know-when-a-folder-is-missing.md)
- Story: [Set the port for hostnames](../stories/011-set-the-port-for-hostnames.md)
- Story: [Choose which Docker](../stories/012-choose-which-docker.md)
- Story: [Read the server's log](../stories/013-read-the-servers-log.md)
- Story: [Find a site](../stories/014-find-a-site.md)
- Story: [Recover from a failed load](../stories/015-recover-from-a-failed-load.md)
- Decision: [Every change rebuilds the server](../decisions/002-every-change-rebuilds-the-server.md)
- Decision: [One shared port for hostnames](../decisions/003-one-shared-port-for-hostnames.md)
- Decision: [A site needs a port, a hostname or both](../decisions/004-a-site-needs-a-port-a-hostname-or-both.md)
- Decision: [Sidebar, sites and one site](../decisions/005-sidebar-sites-and-one-site.md)
- Decision: [Say what is wrong, and offer one way to try again](../decisions/006-say-what-is-wrong-and-offer-try-again.md)
- Decision: [Ask about folders only on this machine's Docker](../decisions/007-ask-about-folders-only-on-this-machines-docker.md)
- Decision: [Removing a site asks first](../decisions/008-removing-a-site-asks-first.md)
- Decision: [Settings change only when saved](../decisions/010-settings-change-only-when-saved.md)
- Decision: [Field errors sit under the form](../decisions/011-field-errors-sit-under-the-form.md)
- Decision: [Docker unreachable never hides sites](../decisions/012-docker-unreachable-never-hides-sites.md)
