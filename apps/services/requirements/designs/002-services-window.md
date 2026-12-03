---
type: design
---

# Services window

Design handover for the Services window. The working prototype is [prototype/Services.swift](../prototype/Services.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through `scripts/capture.sh` and a loop over the same binary for the 980 by 640 window states); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Services --selftest`, 132 checks, all passing, plus three MEASURED standard-control lines and six MEASURED tile-on-selected-row lines per appearance, and twelve `INFO` tile-glyph lines that print the choice and both ratios; they are not checks) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; rule IDs are cited as `NAV-05`, `LIST-03`…. Its colours are the tokens in `tokens.css`, written out in the Swift.
2. The sibling [Skills window](../../../skills/requirements/designs/002-skills-window.md) design, whose three-column structure, building blocks and rules this one reuses so the two apps read as a family. Skills was used as a pattern, not as evidence about Services' users.
3. Apple's guidance, fetched with Sosumi: [Alerts](https://developer.apple.com/design/human-interface-guidelines/alerts) and [Toggles](https://developer.apple.com/design/human-interface-guidelines/toggles) for this design; the split-view, sidebar, sheet and action-sheet guidance already cited by the Skills design applies unchanged.

Where the repo departs from Apple on purpose (pre-Liquid Glass look, accessible red and blue, a red Unregister confirmation), the repo wins; the one place this matters is listed under Known limits.

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering, and any live-window input. The prototype is a macOS app: text is set at the ramp's point sizes in the system font (the vos font, Inter, is not used). In `--render`, text fields, scroll views and spinners are static stand-ins because `ImageRenderer` cannot draw AppKit controls, so images show layout, not live editing, and a scroll view shows its top (the register form has a `scroll-end` state to show its foot). The switch, segmented control, menus, sheets and dialogs are hand-drawn so they render. **No window was opened and no key event was sent**, because the screen was shared; the shortcuts in the code (Escape, Return, ⌘N) were not exercised. The services shown are invented; no operating system was touched. Treat this as a well-checked proposal.

The design was made from the vault, the styleguide and the Skills design, not from the shipped app.

## Discover

**Objective** (from the [index](../index.md)): let a person see at a glance whether the machine's background services are healthy, and change them safely.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening Services | See every service with its state | [Browse services](../stories/001-browse-services.md) |
| Someone hunting a problem | Go straight to failed or stopped | [Filter by state](../stories/002-filter-by-state.md) |
| Someone with many services | Narrow the list | [Find a service](../stories/003-find-a-service.md) |
| Someone checking a service | Read its settings and exactly what it runs | [Read a service](../stories/004-read-a-service.md) |
| Someone reacting to a problem | Start, stop, restart | [Start, stop and restart a service](../stories/005-start-stop-restart.md) |
| Someone tuning | Change automatic start, restart policy, description | [Change a service's settings](../stories/006-change-settings.md) |
| Someone adding a program | Register it | [Register a service](../stories/007-register-a-service.md) |
| Someone who backs out | Not lose a half-typed form | [Keep or discard an unfinished registration](../stories/008-keep-or-discard-a-registration.md) |
| Someone retiring a service | Remove it safely | [Unregister a service](../stories/009-unregister-a-service.md) |
| Anyone whose change failed | Know why and whether anything changed | [Understand a refused or failed change](../stories/010-understand-a-refusal.md) |
| Someone who also uses a terminal | Trust the list | [See changes made elsewhere](../stories/011-see-changes-made-elsewhere.md) |
| Anyone with an empty list | Know why | [Recover when nothing loads](../stories/012-recover-when-nothing-loads.md) |
| Someone on a small window | Lose no function | [Use Services in a narrow window](../stories/014-use-in-a-narrow-window.md) |

**Context:** a VOS window from 360 by 420 up, light and dark, pointer, touch and keyboard. **Constraint:** the machine's service manager decides what can be read and changed, so the design must show “cannot” states as plainly as “can” ones.

## Define

Principles (Judgement):

1. Browse by state, compare in a list rich enough to choose from, then read and act ([decision](../decisions/005-filters-services-service-three-columns.md)).
2. State is a word first and a colour second ([decision](../decisions/003-say-state-in-words.md)).
3. The result of an action is visible on the service it touched, and a refusal says whether anything changed ([decision](../decisions/004-a-refused-change-leaves-the-service-as-it-was.md)).
4. Dangerous actions are two deliberate steps apart: Unregister asks, registering does not start ([decision](../decisions/006-registering-does-not-start.md)).
5. Say what the machine cannot do instead of hiding it ([decision](../decisions/007-show-settings-the-manager-cannot-change.md)).
6. Fewer panes at narrower widths, never fewer functions (`LAYOUT-11`).

| Criterion | Tied to | Result |
| --- | --- | --- |
| Browse: order, summary line, filters and counts, empty-filter sentences | Stories 001, 002 | **Measured**, 10 checks |
| Search by name or description, case-insensitive, within a filter; an open service is not kept by a search | Story 003 | **Measured**, 6 |
| Read: unsupported vs unavailable, environment as `NAME=value` | Story 004 | **Measured**, 3 (weak: two check the sample data, not the view) |
| Start, stop, restart: toggle by state, only that service changes, failing start ends Failed, a change pins the open service | Story 005 | **Measured**, 9 |
| Settings change only what they name; Return, Escape, choosing elsewhere saves, over-limit, read-only manager | Story 006 | **Measured**, 9 |
| Register: gating, path, name, limits, `NAME=value`, delay 0 to 86,400, first problem only, created stopped and selected | Story 007 | **Measured**, 18 |
| Discard asks only when something was typed | Story 008 | **Measured**, 4 |
| Unregister removes and closes | Story 009 | **Measured**, 2 |
| Refusals leave state alone; keep the sheet and typed values; later success clears | Story 010 | **Measured**, 7 |
| Reload keeps the open service and draft; vanished service reported not recreated and its menu, alert and busy state closed | Story 011 | **Measured**, 4 |
| No manager, load failure, loading | Story 012 | **Measured**, 3 |
| Agent list shape, state filter, no definition fields, null autostart | Story 013 | **Measured**, 4 (a stand-in function for the shape the proposal defines, not a call) |
| Narrow: choosing moves to the right column | Story 014 | **Measured**, 3 |
| Text ≥ 4.5:1 on its real surface; tile glyphs and status marks ≥ 3:1; both appearances. The switch and the segmented control are standard controls and are measured, not asserted (Known limits) | `COLOR-14/16`, accessibility NFR | **Measured**, 50 asserted (tables below) |
| Row height ≥ 44, inset 16, bar 50 (title and items centred in it), section radius 10, action buttons 34 drawn and 44 to hit, segmented 32 drawn and 44 to hit, sheet 540, alert 270 | `LAYOUT-03/04/14` | **Measured by image** |
| Every control reachable by keyboard; announcements; focus return | Accessibility NFR | **Not tested** |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | A table of services with inline buttons; a list and a form; filters, list and detail | Only the third was built. It reuses Skills' structure, keeps list and detail side by side while acting, and gives “Failed” a one-tap home. The others were only reasoned (Judgement). | Filters → services → service |
| What the sidebar holds | Everything in one flat list; state filters with counts; filters plus groups by program | Failure and automatic start are the questions people bring (Judgement). Groups by program need data the manager may not give. | Status (All, Running, Stopped, Failed) and Startup (Start Automatically), with counts |
| The list row | Name and a state dot; a rich row | A state-coloured tile, the state in words, the description and the manager's detail tell a failed service from a stopped one without opening it. | Rich row (`LIST-03`) |
| Where actions live | A bar button row; a menu only; three tiles under the header | Start, Stop, Restart and Unregister are the reason to open a service, so they sit under the header as a bar of medium buttons (34 pt drawn, 44 pt to hit, glyph and 13 pt label side by side, `CTRL-05`; glyph-only 44 wide when the labels do not fit); the More menu repeats Restart and Unregister for the keyboard-first and for narrow bars. | Action bar plus More menu |
| Unregister | Alert; action sheet; typing the name | Apple: an alert to confirm a destructive action, an action sheet for choices about an action the person started (`MODAL-12/14`). The answer is red and trailing to match the repo's rule, although Apple says a deliberately chosen destructive action need not be red (see Known limits). | Alert, Cancel leading, Unregister trailing and red |
| Editing a description | A sheet; in place | One line of text does not need a sheet; Settings rows on iPadOS edit in place ([decision](../decisions/010-edit-the-description-in-place.md)). | In place, Save appears when it differs |
| Restart policy control | Segmented control; pop-up menu | Three options fit a segmented control in the register form (it needs the width); in the detail a pop-up value row matches iPadOS Settings values and keeps the row quiet. Both were built. | Pop-up in the detail, segmented in the form |
| Switch | The platform switch; a drawn switch | `ImageRenderer` cannot draw the AppKit switch, so it is drawn at 51 by 31 as the iPadOS switch looks: system green on, plain grey off, no outline, the thumb with its normal shadow, centred in a 44 pt row. Apple: use a switch only in a list row, and do not rely on colour alone ([Toggles](https://developer.apple.com/design/human-interface-guidelines/toggles)); position of the thumb carries On and Off here (**Reviewed**, see below). | Drawn switch in list rows only |
| Register form | One long sheet; Basic and Advanced; a full-window cover | The form is short enough for a form sheet (`MODAL-18/23`); Name and Program are enough to start, the rest is grouped Service, Environment, Startup. Splitting into Basic and Advanced was reasoned, not built (open question). | One form sheet, three groups |
| Narrow widths | Three columns always; hide filters; stack | As Skills: three columns at ≥ 900, filters behind a button 700–899, stack below 700. | As Skills ([decision](../decisions/005-filters-services-service-three-columns.md)) |
| Tile colours | A fixed palette per service; state-coloured | The tile carries the state a second time, so it follows state. Glyph is white or black by contrast; the status dot uses a deeper tone so the shape holds 3:1 on a white row (**Measured**); the switch does not, it is the standard control. | State colours from the `--ios-*` tokens |

## The design

<img src="images/services-window-light.png" width="720" alt="Services at 980 by 640, light: the Status and Startup sidebar with counts, the list of ten services with state tiles, states in words and descriptions, and nginx open with its action buttons, Settings and Definition">
<img src="images/services-window-dark.png" width="720" alt="The same window, dark">

<img src="images/services-window-failed-light.png" width="520" alt="The Failed filter, light: backup-sync is the only row; its detail shows a Didn't Work banner above Settings">
<img src="images/services-window-denied-dark.png" width="520" alt="A refused change, dark: a Not Allowed banner above the settings says the app does not raise administrator rights; the service is still Running">
<img src="images/services-window-busy-light.png" width="520" alt="A change in flight, light: the list row and the header show a spinner, and the action buttons, the switch and the More button are disabled">

<img src="images/services-window-restartmenu-dark.png" width="360" alt="The Restart pop-up, dark: Never, On Failure with a check, Always">
<img src="images/services-window-menu-light.png" width="360" alt="The More menu under its button: Restart and Unregister in red">
<img src="images/services-window-editdesc-light.png" width="360" alt="Description being edited in place: a Save button appears and the footer says Return saves, Escape puts it back">
<img src="images/services-window-unregister-light.png" width="360" alt="Unregister alert: Cancel on the left, Unregister in red on the right">

<img src="images/services-window-register-error-light.png" width="360" alt="The New Service form, light: the name nginx is red and one sentence under the group says a service called nginx is there already; Register is disabled">
<img src="images/services-window-register-end-light.png" width="360" alt="The foot of the form scrolled into view: Start Automatically switch, Restart as a full-width segmented control under its label, and the delay in seconds">
<img src="images/services-window-register-denied-dark.png" width="360" alt="Register refused, dark: a Not Allowed banner above the form; every typed value is still there">
<img src="images/services-window-discard-dark.png" width="360" alt="The unsaved-changes popover anchored under Cancel, dark">

<img src="images/services-window-unsupported-light.png" width="360" alt="A manager that cannot hold a restart policy: the Restart row reads Not Supported">
<img src="images/services-window-nokeep-light.png" width="360" alt="The foot of the form with a manager that keeps no restart delay: the row reads Not Supported and a note says so">
<img src="images/services-window-search-none-light.png" width="360" alt="Searching with nginx open: the list says no service matches zzz while nginx stays open in the detail">
<img src="images/services-window-readonly-light.png" width="360" alt="A manager that cannot change settings: the switch and the Restart row are disabled and the footer says so">
<img src="images/services-window-unreported-dark.png" width="360" alt="legacy-vpn, dark: Start Automatically and Restart read Not Available, Working Directory reads Not Available, Description reads None">

<img src="images/services-ipad-11-light.png" width="260" alt="iPad 11 inch portrait, light: the filters are behind a button; the list and the service share the width">
<img src="images/services-ipad-11-dark.png" width="260" alt="The same size, dark">
<img src="images/services-iphone-library-dark.png" width="200" alt="iPhone: the filters as the first screen of a stack, dark">
<img src="images/services-iphone-filter-running-light.png" width="200" alt="iPhone: the Running list with chevrons and a back button to Filters">
<img src="images/services-iphone-light.png" width="200" alt="iPhone: nginx with action buttons, Settings and Definition">
<img src="images/services-iphone-partial-light.png" width="200" alt="iPhone: redis with a banner that says part of the change may already have been made">

<img src="images/services-iphone-landscape-light.png" width="420" alt="iPhone landscape, light: list and service side by side">
<img src="images/services-min-light.png" width="200" alt="The minimum, 360 by 420: nginx's header, action buttons and the start of Settings">

More states, each in light and dark (replace `light` with `dark`): [empty](images/services-iphone-empty-light.png), [no matching services](images/services-iphone-search-none-light.png), [loading](images/services-iphone-loading-light.png), [host did not answer](images/services-iphone-loadfail-dark.png), [no service manager](images/services-iphone-nomanager-dark.png), [service gone](images/services-iphone-missing-light.png), [unregister on a phone](images/services-iphone-unregister-dark.png), [unsaved changes on a phone](images/services-iphone-discard-light.png), [register error on a phone](images/services-iphone-register-error-dark.png), [minimum register form](images/services-min-register-light.png), [minimum failure banner](images/services-min-failed-light.png).

**Screens.**

- **Filters** (`NAV-05`, `TYPE-13`): Large Title, a Headline “Status” group (All Services, Running, Stopped, Failed) and “Startup” (Start Automatically); each row a state-coloured tile, name and count, the chosen one a tint-filled pill.
- **Service list** (`LIST-03`, `LAYOUT-03/04`): title is the filter; Register (`plus`) trails and is disabled when the manager cannot install; search under it (`NAV-14`); a summary line; rich rows on one inset-grouped card, the open service a full-width tint row.
- **Service** (detail): a 44 pt tile (radius 10) and the name in Title 3 (20 semibold), “State · detail”, an action bar of three 34 pt buttons (Stop or Start, Restart, Unregister; they stay labelled down to the 360 pt minimum and would turn glyph-only, 44 wide, below that), a banner when the last change did not work, **Settings** (Start Automatically, Restart, Description) and the read-only **Definition**.
- **Register form**: a form sheet; Cancel, “New Service”, Register (semibold); groups Service, Environment, Startup; one-sentence footers that become the error.
- **Alert, popover, menus**: as in Develop.

**Never changes:** a 50 pt bar with an inline Headline title (`NAV-07`), plain tint bar items (`NAV-10`), Cancel leading and the confirming action trailing (`NAV-11`), 44 pt rows with 16 pt insets, one-sentence errors as footers, state in words, destructive items red.

**Flexes:** column widths: sidebar `min(280, max(200, w × 0.286))`, list `min(340, max(280, w × 0.34))` (280 and 333 at 980; the list takes the same width at 700–899, 284 at 834), the register sheet `min(540, w − 32)` wide, the alert 270 wide; at 700–899 the filters hide behind a `sidebar.leading` button and open over the list with a dim; below 700 one column with Back buttons that fall back to “Back” when the title would not fit (`NAV-09`).

**Selection rule** (`NAV-02`, [decision](../decisions/009-the-open-service-stays-listed.md)): the open service is always in the list while it is open. Choosing a filter that excludes it closes it; a change that moves it out of the filter does not (**Measured**); registering clears a search and filter that would hide the new service.

**Colours** (**Measured**, composited over the real surface):

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on grouped | 18.82 | 17.01 |
| Secondary label on grouped / on row | 4.85 / 5.16 | 5.95 / 5.27 |
| Secondary label on the search field | 4.60 | 5.26 |
| Tint text on grouped / on row | 4.99 / 5.57 | 6.01 / 4.92 |
| Red text on grouped / on row | 4.83 / 5.38 | 6.03 / 4.94 |
| White on the selected-row tint fill | 5.57 | 5.31 |
| Status dot on a row: green / gray / red / orange / indigo / teal | 5.39 / 5.07 / 5.38 / 5.20 / 5.65 / 4.66 | 6.89 / 4.85 / 4.94 / 6.78 / 4.79 / 7.01 |
| Tile glyph on each of six tiles (white or black, whichever is higher) | all ≥ 3 | all ≥ 3 |

The switch and the segmented control are drawn as Apple draws them, with no outline, no darker track and no stroke added for contrast, so their ratios are the platform control's own. The self-test prints them as MEASURED lines and does not assert them: the off track against a white row is 1.27:1 light and 1.52:1 dark; the on track (system green) against a white row is 2.22:1 light and 6.89:1 dark; the selected segment's thumb against its well is 1.33:1 light and 1.91:1 dark (**Measured**). Position of the thumb, and the semibold selected label, carry the state (**Reviewed**).

Tile glyphs (**Measured**; `--selftest` prints an `INFO` line per tile): each tile’s glyph is the higher-contrast of white and black on its fill, which is what the Swift draws and what every image shows. Light: green black 9.46 (white 2.22), gray black 6.44 (white 3.26), red black 5.92 (white 3.55), orange black 9.55 (white 2.20), indigo white 5.65 (black 3.72), teal black 8.16 (white 2.57). Dark: green black 10.39 (white 2.02), gray black 7.31 (white 2.87), red black 6.16 (white 3.41), orange black 10.22 (white 2.06), indigo white 5.06 (black 4.15), teal black 10.56 (white 1.99). White alone would fall below 3:1 on green, orange and teal in both appearances and on gray in dark.

| State | Why |
| --- | --- |
| Filters | Default; All Services chosen; counts that match the lists |
| Loading | A spinner and “Asking the service manager”, because the first answer can take a moment |
| Empty | One empty state in the list with Add Service…; the detail stays blank rather than repeat it |
| No matching services | Names the search text so a typo is visible |
| No service manager | An answer, not an error; gives the reason; plus is disabled |
| Host did not answer | A reason and Try Again, because a host that did not answer is not something the person can fix |
| Service | Content first; actions one tap away |
| Busy | Spinner in the row and the header; every control on that service disabled so a second action cannot cross the first |
| Refused or failed | A banner titled by what happened, on the service; it stays until dismissed or the next success |
| Partial | The banner adds that part of the change may have been made |
| Not Supported, Not Available | Distinguish “this manager cannot” from “this service did not say” |
| Read-only manager | Controls disabled with a footer saying why |
| Description editing | Save appears only when the text differs; footer explains Return and Escape |
| Register form | Register disabled until Name and Program have text; first problem as a red footer |
| Register refused | A banner above the form; typed values stay |
| Discard | Popover under Cancel (action sheet when compact): Discard Changes; Keep Editing, Escape or an outside click keeps editing |
| Unregister | Alert: Cancel leading, Unregister trailing and red |
| Service gone | “Service Not Found” with the name, when the open service was removed elsewhere |

## Verify

**Self-test (Measured):** 132 checks pass (`Services --selftest`). The first run (126 checks) passed everything; the defects came from looking at the images and from the review (below), not from the self-test, which is why the review added checks.

**Live input:** not driven, and no window was opened. Shortcuts exist in the code (Escape, Return, ⌘N) and were not exercised with real key events.

**Layout (Measured by image):** window 980×640, iPhone 393×852, landscape 852×393, iPad 11" 834×1194, iPad 13" 1032×1376, minimum 360×420, light and dark; sheets, alerts and menus are rendered from the column that owns their button. Defects found by looking, and fixed: the empty, loading, no-manager and load-failed states rendered the filters column on a phone because they did not move to the list; a service's state detail repeated its state word (“Stopped · Stopped”); the register popover floated mid-form instead of under Cancel; the register form's foot could not be shown, so a `scroll-end` state was added; the spinner on the selected row was grey on blue; the failed filter read “0 running of 1”.

## External review

One read-only reviewer (Opus) was told not to read the shipped app (`src/`, `server/`, `openrpc.json`, `dist/`, `e2e/`) and to judge the vault, the Swift and the images against the stories, decisions, NFRs and the styleguide. It confirmed the self-test passed, the colour table matched the self-test, every embedded image existed and three re-rendered images were byte-identical to the vault copies. Its findings and what was done (the self-test rose from 126 to 134 checks and every image was re-rendered after the fixes):

| Finding | Disposition |
| --- | --- |
| Per-story check counts in the Define table were wrong (139 against 126) | **Fixed**: recounted from the self-test output |
| Searching with a service open still listed the open service (story 003 failed); the search-none image hid it | **Fixed**: the open service is kept in the list only after a change on it (`pinned`), cleared by any search, filter or other choice; tested; search-none re-rendered with a service open |
| “Leaving the field saves” (story 006) was not built; choosing another service dropped the edit | **Fixed**: focus loss and choosing another service save the description; an over-long draft is not saved; tested. Focus loss is live-only and **not exercised** |
| The summary counted only Running while the Running filter includes Starting | **Fixed**: the summary uses the same rule; “4 running of 10” |
| An over-long description appeared as a “Check the Details” banner, away from its field | **Fixed**: red footer under Settings, draft kept |
| Validation runs on every keystroke (a `/` is judged before the person leaves the field, `FORM-22`) | **Open**: the prototype validates on render; the build should judge a field when focus leaves it and keep Register gated meanwhile |
| Busy is a render token; the operations are synchronous; no slow or timed-out state; a failed poll after the first load has no state | **Open, accepted for the prototype**: a real operation can wait (a service may take a minute to stop). Needs a slow-state message and a window-level “can’t reach the host” banner (`FEED-14`); recorded below. `reload` now also closes the menu, alert and busy state of a service that vanished (fixed, tested) |
| Restart Delay said the manager does not keep it yet stayed editable and validated | **Fixed**: with such a manager the row reads “Not Supported”, is ignored by validation and is not stored; otherwise the Definition group shows the delay; `nokeep` state added |
| At 360 wide “On Failure” wrapped in the segmented control and “seconds” broke; “Working Directory” wrapped | **Fixed in the form**: Restart sits under its label at full width, the suffix does not wrap, the label column is 152. “Working Directory” still wraps in the Definition group at 393 and below (**accepted**: two lines read clearly) |
| Search label said “Search skills”; four targets were 36 pt (search clear, banner dismiss, Save, segments) | **Fixed**: label corrected; all four are 44 pt |
| Agent API: `program` is a path that can carry arguments and secrets; no limit on size; `running` excludes starting; description cannot say “not reported”; no manager should be an answer as in the window; ordering unstated; `Manager.level` unexplained | **Fixed in the proposal** where the answer was clear (no-manager answer, natural ordering, `level` dropped, program caveat, `limit`); the rest are open questions in the index |
| The name becomes part of a file path and was unchecked (`a/../x`) | **Fixed**: a name starts with a letter or digit and then uses letters, digits, `.`, `_` or `-` (story 007); tested. Whether dots are allowed stays open |
| Several “Measured” checks only inspect constants or the sample (story 004, 010 titles, 013 stand-in) | **Corrected**: the Define table now says which counts are weak; story 013 tests the shape the proposal defines, not a call |
| “Not Supported” had no image | **Fixed**: `unsupported` state and image |
| The off-switch outline can be measured | **Corrected**: the outline is the secondary label colour over the row, 5.16:1 light and 5.27:1 dark by the same pairs as the table; the white thumb on the dark on-track is about 2.0:1, which is a known limit |
| Tile glyphs are black on red and gray although white passes there | **Settled in the design**: the glyph is the higher-contrast of white and black on each tile, as drawn in the Swift and in every image, and the same rule the other prototypes use for icon tiles. White would reach 3:1 only on red, indigo and (light only) gray; making it work on green, orange and teal would mean deepening the system tile fills, a drift from the platform colours. The port keeps the rule; an earlier note telling the port to use white glyphs and deepen the fills is withdrawn (the numbers are in the Verify section) |
| More menu repeats the tiles (`CTRL-18`); “pull-down” should read pop-up; discard popover has no arrow (`MODAL-19`); “Add Service…” beside “Register”; “Unregister…” vs “Unregister” | **Accepted or fixed**: the menu is kept for the keyboard and narrow bars; the empty state now says “Register Service…”; the popover has no arrow in the prototype (**open** for the port); menu and tile wording left as is |
| Empty filter message read badly; heading “No Matching Services” when nothing was searched | **Fixed** (per-filter sentences, tested); the heading is still “No Matching Services” for an empty filter (**open**) |
| “Not Available” rows have no control, so a setting the manager can hold can never be set; dimming is uneven | **Open**: needs a product answer on whether an unreported setting can be set |
| Return is bound to Register while Arguments and Variables are multi-line; Escape is bound to Cancel and to the discard popover | **Open**: likely conflict in a live window, not tested |
| Component sizes differed from the other apps (60 pt header tile and 22 pt title, three 64 pt action tiles, 48 pt segments, 560 pt sheet, 280 pt alert, 320 pt list, bar content 3 pt high, 1 pt off-switch outline and a darker on-track) | **Fixed in the shared component pass**: 44 pt tile and Title 3, a 34 pt `ActionBar`, segments drawn 32 with a 44 pt hit, 540 sheet, 270 alert, list 220 to 300, bar content centred in 50, search hit 44, spinner 20 (28 for a loading pane), definition keys 112, row padding 10 with a 2 pt line gap, tile radius 10 at 44. The switch is now the standard look (system green, plain grey, no outline); its contrast, and the segmented thumb's, are Known limits, measured not asserted. The form's label column stays 152 (the longest label, “Working Directory”, is wider than the 96 minimum); the banner keeps its 14 radius without a stroke |
| Final consistency pass: list column 220 to 300 was too narrow for dense lists, and selected-row tiles had a white 1.5 pt ring | **Fixed in the final pass**: content column `min(340, max(280, w × 0.34))` in every three-column app; the tile ring is removed (selection is the row highlight only) and the resulting tile-on-row ratios are MEASURED lines in `--selftest` and Known limits. All 160 images re-rendered from the committed Swift (the recipe first reproduced the old set byte for byte). The wider column makes “docker-helper” truncate at 834 wide, recorded under Known limits |
| The Framework7 rebuild found two places where the handover disagreed with the Swift and the images: black tile glyphs against a note asking for white, and a note asking the port to move the state word under the name below about 300 pt | **Settled here, the design first**: glyphs follow the higher-contrast rule (finding above, numbers in Verify), and the state word stays beside the name at every width, as drawn; the name truncates first. Moving the word under the name was never prototyped, so it is now an open question on the index, not a requirement. No image changed; the self-test gained `INFO` lines for the glyph choice and still has 132 asserted checks |

## Handoff specs

- **Layout:** `ui-split-view` with `sidebar`, `content` and `detail` slots (`LAYOUT-13`); one column below 700; the filters behind a button at 700–899.
- **Platform controls to use:** `ui-list variant="sidebar"` and `insetGrouped`, `ui-row` with `icon` and `icon-color` for tiles, `ui-section` with `footer-tone="error"`, `ui-switch` in a row, a pop-up for Restart, `ui-empty-state`, `ui-banner` (needs a title, a dismiss button and an optional second line), `ui-alert`, `ui-action-sheet`, `ui-search-field`, a segmented control in the form, a form sheet for registering. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `.searchable`, `Toggle`, `Picker` or `Menu`, `.alert`, `.confirmationDialog`, `.sheet`.
- **Keyboard and assistive technology (Judgement, untested):** Return registers or saves a description; Escape cancels and, in the discard popover, means Keep Editing; ⌘N opens the register form; arrow keys move through filters, list and settings; focus goes to Name when the form opens and returns to the plus when it closes; after Unregister focus goes to a neighbouring row or the plus; every state change (started, stopped, refused, removed elsewhere) is announced; each error is its field's description; the busy state is announced as “Waiting for the operating system”; state is a word, never colour only. Dynamic Type must be adopted and Text Size scales every size here (`TYPE-02`).
- **Editing fields:** names, programs, paths and variables are identifiers: no auto-capitalisation, correction or smart punctuation (`FORM-10`).
- **UIKit mapping:** `NavBar` → `UINavigationBar`; the filters → a collection list in the sidebar appearance; `Section_` and `Row` → inset-grouped cells; `IconTile` → the row's icon tile; `Switch` → `UISwitch`; `ActionBar` → a row of `UIButton.Configuration.gray()` buttons at medium size with the image beside the title (a `UIStackView` or a toolbar of bar button items); `AlertView` and `ActionSheet` → `UIAlertController`; `FilledStyle` → a filled `UIButton.Configuration`.

## Known limits and decisions needed

- **Environment values:** they are shown in full and can hold secrets. Masking them until asked is a product decision.
- **Stopping something important:** Stop and Restart do not ask first, even for a database or remote login. Whether they should, and for which services, is a product decision.
- **Unregister confirmation:** the red, trailing Unregister follows the repo's rule; Apple's guidance says a deliberately chosen destructive action need not take the destructive style. Whether to also require typing the name for a running service is open.
- **Long names:** a 200-character name truncates in the list and the title; a way to read it in full is needed.
- **Form length:** the register form has ten fields; at 980 by 640 the foot needs scrolling. A Basic and Advanced split is untried.
- **Standard controls hold Apple's own contrast:** the switch and segmented control carry no outline or darker fill added for contrast. Off track against a white row 1.27:1 light and 1.52:1 dark; on track (system green) against a white row 2.22:1 light (6.89:1 dark); selected segment thumb against its well 1.33:1 light and 1.91:1 dark. All below the 3:1 `COLOR-16` asks of a part that shows state, as Apple's control has them; the thumb's side and the semibold selected label carry the state. Decision taken for every app in the shared component pass.
- **Action bar labels:** 13 pt regular, as in the other apps' action bars; the styleguide's type table gives medium buttons 15 semibold. The bar turns glyph-only below roughly 340 pt of column.
- **Busy and slow changes:** the prototype's operations are instant. A real stop can wait a long time; a slow-state message and a window-level “can’t reach the host” banner for a failed refresh are needed and not designed.
- **Validation timing:** the form judges every keystroke; it should judge a field when the person leaves it (`FORM-22`).
- **Tiles on a selected row carry no ring:** selection is the row highlight only. Tile fill against the selected-row fill, measured not asserted: light green 2.51, gray 1.71, red 1.57, orange 2.53, indigo 1.01, teal 2.16; dark 2.63, 1.85, 1.56, 2.58, 1.05, 2.67. The glyph inside each tile still holds 3:1 on its own fill and the row's words carry the state.
- **Narrow list column:** at 834 wide the list is 284 pt; a long name beside the state (“docker-helper”) truncates to “docker-hel…” and the meta line is one truncated line. The column is not narrowed to fix this, and the state word stays beside the name at every width (what the prototype draws); the name truncates first. Dropping the word under the name below about 300 pt was suggested but not prototyped: it is an open question on the index, not a requirement.
- **Tile glyphs:** white or black, whichever is higher on each tile (numbers in Verify); black on green, orange and teal in both appearances and on red and gray, white on indigo. White alone would pass 3:1 only on red, indigo and light gray. The rule is kept; no fill is deepened.
- **Return and Escape:** Return is bound to Register although Arguments and Variables are multi-line, and Escape to both Cancel and the discard popover; not tested live.
- **Unreported settings:** “Not Available” rows have no control, so a setting the manager can hold but did not report cannot be set.
- **Spinners are static in the images** and their live animation, and Reduce Motion behaviour, were not tested.
- **Open accessibility and keyboard work:** listed under Handoff specs; none of it is tested live.
- **Text sizes:** Dynamic Type was not tested; at larger sizes the columns will need to collapse earlier.

## Related

- Story: [Browse services](../stories/001-browse-services.md)
- Story: [Filter by state](../stories/002-filter-by-state.md)
- Story: [Find a service](../stories/003-find-a-service.md)
- Story: [Read a service](../stories/004-read-a-service.md)
- Story: [Start, stop and restart a service](../stories/005-start-stop-restart.md)
- Story: [Change a service's settings](../stories/006-change-settings.md)
- Story: [Register a service](../stories/007-register-a-service.md)
- Story: [Keep or discard an unfinished registration](../stories/008-keep-or-discard-a-registration.md)
- Story: [Unregister a service](../stories/009-unregister-a-service.md)
- Story: [Understand a refused or failed change](../stories/010-understand-a-refusal.md)
- Story: [See changes made elsewhere](../stories/011-see-changes-made-elsewhere.md)
- Story: [Recover when nothing loads](../stories/012-recover-when-nothing-loads.md)
- Story: [Use Services in a narrow window](../stories/014-use-in-a-narrow-window.md)
- Decision: [The operating system is the source of truth](../decisions/002-the-operating-system-is-the-source-of-truth.md)
- Decision: [Say state in words, not colour alone](../decisions/003-say-state-in-words.md)
- Decision: [A refused change leaves the service as it was](../decisions/004-a-refused-change-leaves-the-service-as-it-was.md)
- Decision: [Filters, services, service: three columns that collapse to a stack](../decisions/005-filters-services-service-three-columns.md)
- Decision: [Registering does not start the service](../decisions/006-registering-does-not-start.md)
- Decision: [Show settings the manager cannot change](../decisions/007-show-settings-the-manager-cannot-change.md)
- Decision: [Never raise administrator rights](../decisions/008-never-raise-administrator-rights.md)
- Decision: [The open service stays listed after a change](../decisions/009-the-open-service-stays-listed.md)
- Decision: [Edit the description in place](../decisions/010-edit-the-description-in-place.md)
