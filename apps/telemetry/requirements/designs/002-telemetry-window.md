---
type: design
---

# Telemetry window

Design handover for the Telemetry window. The working prototype is [prototype/Telemetry.swift](../prototype/Telemetry.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through `scripts/capture.sh`); none was drawn or captured anywhere else. All data in the images is invented sample data: nothing was read from the platform.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Telemetry --selftest`, 178 checks, all passing) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; rule IDs are cited as `NAV-05`, `LIST-03` and so on. Its colours are the tokens in `tokens.css`, written out in the Swift.
2. The vault: [index](../index.md), stories, decisions. They came from a brief that described the shipped app; the design was made from the vault, not from the app.
3. Apple's guidance, fetched with Sosumi: [Split views](https://developer.apple.com/design/human-interface-guidelines/split-views), [Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars), [Segmented controls](https://developer.apple.com/design/human-interface-guidelines/segmented-controls), [Alerts](https://developer.apple.com/design/human-interface-guidelines/alerts), [Color](https://developer.apple.com/design/human-interface-guidelines/color) (do not rely on colour alone), [Charts](https://developer.apple.com/design/human-interface-guidelines/charts).

Where the repo departs from Apple on purpose (pre-Liquid Glass look, accessible red and blue), the repo wins.

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering. **Live-window input was not tested**: no window was opened and no key or pointer event was sent; only `--selftest` and `--render` were run. The prototype is a macOS app: text is set at the ramp's point sizes in the system font (the vos font, Inter, is not used). In `--render`, text fields and scroll views are static stand-ins because `ImageRenderer` cannot draw AppKit controls, so images show layout, not live editing or scrolling; the segmented control, alerts and spinner are hand-drawn so they render. The segmented controls, alert, spinner and list rows are hand-drawn even in the live window (the platform controls would work there; the keyboard and screen-reader spec below therefore cannot be checked in this prototype). The auto-refresh timer, the real clipboard and the two-second probe delay exist in the code for the live window but were never run. Treat this as a well-checked proposal.

## Discover

**Objective** (from the [index](../index.md)): let a person see what happened and why something failed, without leaving the window.

| Person | Need | Story |
| --- | --- | --- |
| A developer who just triggered a failure | Find the newest failed call | [Browse traces](../stories/001-browse-traces.md), [Show only failed traces](../stories/003-show-only-failed-traces.md) |
| A developer who knows the call | Search by call or app | [Find a trace](../stories/002-find-a-trace.md) |
| Someone debugging one call | See the steps in time, which failed, and the facts of each | [Read a trace’s timeline](../stories/004-read-a-traces-timeline.md), [See which layer a step ran in](../stories/005-see-which-layer-a-step-ran-in.md), [Read a step’s details](../stories/006-read-a-spans-details.md) |
| Someone reading what the code said | Logs inside the trace; logs overall | [Read a trace’s logs](../stories/007-read-a-traces-logs.md), [Browse logs](../stories/008-browse-logs.md) |
| An operator cutting noise | Level, writer, search | [Filter logs by level and writer](../stories/009-filter-logs-by-level-and-writer.md), [Find a log](../stories/010-find-a-log.md) |
| Someone who found a log first | Get to the call it belongs to | [Jump from a log to its trace](../stories/011-jump-from-a-log-to-its-trace.md) |
| Someone reporting a bug | Copy the facts | [Copy details for a report](../stories/012-copy-details-for-a-report.md) |
| Someone learning Telemetry | Make a trace to look at | [Generate sample traces](../stories/013-generate-sample-traces.md) |
| Anyone watching live | New calls appear; failures are not mistaken for emptiness | [Stay current while reading](../stories/014-stay-current-while-reading.md), [Recover when telemetry cannot be read](../stories/015-recover-when-telemetry-cannot-be-read.md), [Know how long data is kept](../stories/016-know-how-long-data-is-kept.md) |

**Context:** a VOS window from 360×420 up, light and dark, pointer, touch and keyboard. Conventions (all **Judgement**): the iPadOS sidebar, list, detail pattern; a waterfall for time; a banner for a failure.

**Constraints:** read-only ([decision](../decisions/001-keep-telemetry-read-only.md)); the record is temporary ([decision](../decisions/003-telemetry-is-kept-in-memory-on-the-host.md)); three layers; at most 100 traces and 300 logs per read.

## Define

Principles (Judgement):

1. Browse, compare, then read: sidebar, list, detail ([decision](../decisions/002-three-columns-that-collapse-to-a-stack.md)).
2. A failure is found without hunting: the row says "N failed", the detail opens on a banner, the step is red ([decision](../decisions/004-a-failure-is-said-in-words-and-counted.md)).
3. Time is read from position: every bar shares the trace's own scale ([decision](../decisions/005-bars-share-the-traces-own-time-line.md)).
4. Nothing is carried by colour alone: layers and severities have a glyph and a word ([decision](../decisions/006-layers-are-named-and-drawn-with-a-glyph.md)).
5. Details come on request, in place: a step or log expands under itself; picking again closes it.
6. Say what could not be done, and keep what was on screen ([decision](../decisions/010-refresh-quietly-while-visible.md)).
7. Fewer panes at narrower widths, never fewer functions (`LAYOUT-11`).

| Criterion | Tied to | Result |
| --- | --- | --- |
| Newest first, headers, 100 cap and its footer, singular header, empty store | Story 001 | **Measured**, 10 checks |
| Search by call or app, case-insensitive, combined header | Story 002 | **Measured**, 5 |
| Failed keeps traces with an error; combines with search | Story 003 | **Measured**, 3 |
| Timeline order, depths, orphans, bars on the trace's own scale and clamped, failure wording and its cause, trace IDs | Story 004 | **Measured**, 11 |
| Pick, deselect, move, clear on opening another trace | Story 006 | **Measured**, 4 |
| Trace logs oldest first, picked log marks its span | Story 007 | **Measured**, 6 |
| Logs newest first, 300 cap, "N Logs" and "X of N Logs" headers, attribute order | Story 008 | **Measured**, 5 |
| Level, writer, persistence across views | Story 009 | **Measured**, 9 |
| Log search by message or app | Story 010 | **Measured**, 3 |
| Show Trace: opens, clears a Failed filter or search that would hide it, no trace, no longer kept | Story 011 | **Measured**, 7 |
| Copy JSON shape and order; Copied; fallback; refusal; refusal does not follow the person; waits for load | Story 012 | **Measured**, 13 |
| Probes: one at a time, finish adds a trace, failing and render logs | Story 013 | **Measured**, 7 (the alert is **not** exercised) |
| Stale read discarded; selection and filters survive; a gone trace keeps its last copy and is flagged; a gone log is flagged | Story 014 | **Measured**, 7 |
| A failed first read says Unavailable; a failed refresh keeps the data; a stale failure is discarded; Try Again reads again; a good read clears both | Story 015 | **Measured**, 5 |
| Layer legend, glyphs, names | Story 005 | Seen in images; not in the self-test |
| Footer text, gone-trace state | Story 016 | Seen in images; the footer string is not in the self-test |
| Text ≥ 4.5:1 and graphics ≥ 3:1 on their real surface, both appearances | NFR Accessibility | **Measured**, 82 (tables below) |
| Row height ≥ 44; search field drawn 36 with a 44 hit area; segmented control drawn 32 (28 segments in a 2 pt well) with a 44 hit area, vertical only | `LAYOUT-03`, `A11Y-01`, `A11Y-02` | Set in the Swift (`minHeight`, `contentShape`); **not measured from pixels**, and the self-test asserts no size |
| Selected segment against its well (standard control, no outline) | `COLOR-16` | **Measured** and reported as a known limit, 1.33 to 1 light and 1.91 to 1 dark; the self-test prints it and neither passes nor fails it |
| Every control reachable by keyboard; announcements | NFR Accessibility | **Not tested** |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Where details open | A separate screen per span; a side panel; in place under the step | Built in place only. A waterfall's value is seeing the other steps while reading one, which a separate screen removes (**Judgement**). | In place, under the step; picking again closes it |
| How a span's time is drawn | A table of durations; bars on one scale; a flame graph | Bars on one scale were built. A table hides overlap; a flame graph is heavy for 3 to 10 steps (**Judgement**). | One bar per step, indented name above it |
| Bar and name layout | Name left of the bar in one row; name above the bar | At 360 points a left name leaves the bar about 100 points, too short to compare. Above the bar both get the full width (**Judgement**, seen in images). | Name above, bar full width |
| Layer colours | Three system hues; three hues plus a glyph and a name | The three colours are only 1.08 to 1.77 to 1 apart from each other (**Measured**), so colour cannot carry the meaning. Each is at least 3.96 to 1 against its surface. | Colour, glyph and name together |
| Failure | Red row; banner; count | A red-only row fails colour-blind readers. Built: word, count, glyph, red ([decision](../decisions/004-a-failure-is-said-in-words-and-counted.md)). | Word, count, glyph and red |
| Severity and result tiles | One colour per severity; glyph plus colour | The warn orange failed 3:1 as an icon tile on white (2.2 to 1) and was darkened. Info and OK-trace tiles were 2.62 to 1 on the dark row (**Reviewed**, the test had exempted Info): Info now uses the tint, and an OK trace uses a neutral gray so the red failures stand out from eight identical blue ticks. Glyph on tile is chosen by contrast; all checked in both appearances (**Measured**). | Colour, glyph and word on every row |
| Failure on a trace | A banner; a header line | A banner stacked above the copy-refusal banner gave two identical red boxes (**Reviewed**, FEED-17), and "3 things failed" said how much but not why. A red line with a glyph plus a second line naming the deepest failed step and its error replaces it. | Header line: count, then "Failed in vnd:vault unlock: the vault is locked" |
| Log filters | A menu; segmented controls; search only | Two four-way segmented controls were built; each fits at 360 points. A menu hides the current choice (**Judgement**). | Two segmented controls with captions "Show" and "Written By" |
| Picked-row highlight | A tint fill; a bar plus bold name | A tint fill dropped red text to 4.38 light and 4.00 dark (**Measured**, failed 4.5). A 3 point tint bar plus semibold passes (4.9 or more). | Bar and weight, no fill |
| Try It | Run buttons in the sidebar; a screen per probe | A screen per probe gives room for what each does and its result. Built. | One screen per probe, with a result row and Show Trace |
| Render Error | Run at once; ask first | Built with an alert ([decision](../decisions/009-ask-before-breaking-the-page.md)). | Alert; Cancel leading, Run Probe trailing and not red (it is not destructive) |
| Narrow widths | Three columns always; hide the sidebar; stack | Same breakpoints as the other vos split views. | Three columns at 900 and up, sidebar behind a button 700 to 899, stack below 700 |
| Trace rows | One line; name, app and time on two lines; three lines when failed | The right-hand column truncated names at 330 points; durations and times now share the name's and app's lines, and the failure count takes a third line. | Two lines, three when failed |

## The design

<img src="images/telemetry-window-light.png" width="720" alt="Telemetry at 1100 by 700, light: the sidebar with Traces and Try It, the list of ten traces with two failures marked in red, and rpc add_keychain_item open with a failure banner, the layer legend and its timeline, one step picked">
<img src="images/telemetry-window-dark.png" width="720" alt="The same window, dark">

<img src="images/telemetry-window-picked-log-light.png" width="520" alt="A log picked inside a trace: its step is marked in the timeline and the log expands to show its step and attributes">
<img src="images/telemetry-window-logs-light.png" width="520" alt="Logs, light: Show and Written By controls, sixteen logs with severity tiles, and a Warn log open with Show Trace">
<img src="images/telemetry-window-logs-dark.png" width="520" alt="Logs, dark">
<img src="images/telemetry-window-search-light.png" width="520" alt="Traces searched for todo: the header reads 2 of 10 Traces">
<img src="images/telemetry-window-probe-dark.png" width="520" alt="Failing Probe finished, dark: the result in red and a Show Trace row; the detail column asks to run a probe">

<img src="images/telemetry-iphone-render-confirm-light.png" width="200" alt="Render Error: the alert asks Break This Page on Purpose, Cancel or Run Probe">
<img src="images/telemetry-iphone-copy-refused-dark.png" width="200" alt="A refused copy, dark: a banner says the clipboard did not take it, above the failure banner">
<img src="images/telemetry-iphone-copy-fallback-light.png" width="200" alt="Copied, with a note that the trace could not be read again and the window's own copy was used">
<img src="images/telemetry-iphone-copied-light.png" width="200" alt="Copied confirmation at the foot of the detail">

<img src="images/telemetry-ipad-11-light.png" width="260" alt="iPad 11 inch portrait, light: the sidebar is hidden behind a button; the list and the trace share the width">
<img src="images/telemetry-ipad-11-sidebar-dark.png" width="260" alt="The same size with the sidebar shown over the list, dark">
<img src="images/telemetry-iphone-sidebar-light.png" width="200" alt="iPhone: the sidebar as the first screen of a stack, Traces with its count">
<img src="images/telemetry-iphone-list-dark.png" width="200" alt="iPhone: the trace list with a back button to Telemetry, dark">
<img src="images/telemetry-iphone-light.png" width="200" alt="iPhone: a trace with its failure banner, legend and timeline, one step opened">
<img src="images/telemetry-iphone-log-light.png" width="200" alt="iPhone: a Warn log with Message, Details, Attributes and Show Trace">

More states, each in light and dark (replace `light` with `dark`; `iphone` with `min` for 360 by 420): [failed filter](images/telemetry-iphone-failed-light.png), [no matching traces](images/telemetry-iphone-search-none-light.png), [no traces yet](images/telemetry-iphone-empty-light.png), [loading](images/telemetry-iphone-loading-light.png), [unavailable](images/telemetry-iphone-unavailable-light.png), [refresh failed](images/telemetry-iphone-readfail-light.png), [logs](images/telemetry-iphone-logs-light.png), [errors only](images/telemetry-iphone-logs-errors-light.png), [no matching logs](images/telemetry-iphone-logs-none-light.png), [a log with no trace](images/telemetry-iphone-log-notrace-light.png), [a log picked in its trace](images/telemetry-iphone-trace-logs-light.png), [a trace that succeeded](images/telemetry-iphone-trace-ok-light.png), [a trace no longer kept](images/telemetry-iphone-trace-gone-light.png), [trace loading](images/telemetry-iphone-detail-loading-light.png), [probe](images/telemetry-iphone-probe-light.png), [probe running](images/telemetry-iphone-probe-running-light.png), [another probe running](images/telemetry-iphone-probe-busy-light.png), [probe done](images/telemetry-iphone-probe-done-light.png), [failing probe done](images/telemetry-iphone-probe-failed-light.png), [landscape](images/telemetry-iphone-landscape-light.png), [iPad mini](images/telemetry-ipad-mini-light.png), [iPad 13 inch](images/telemetry-ipad-13-light.png), [minimum 360×420](images/telemetry-min-light.png).

**Screens.**

- **Sidebar** (`NAV-05`, `TYPE-13`): Large Title "Telemetry"; a Headline "Recorded" group with Traces (and its count) and Logs; a Headline "Try It" group with Probe, Failing Probe and Render Error. The chosen row is a tint-filled pill.
- **Traces list** (`LIST-03`, `LAYOUT-03/04`): inline title; search "Search by call or app"; All and Failed; a header ("10 Traces", or "2 of 10 Traces"); rich rows on one inset-grouped card: a tile (red with ! when it failed, tint with a check otherwise), the call name, app and step count, duration and time, and "N failed" when above zero; the footer "Kept on this host, in memory, until it restarts."
- **Trace** (detail): Copy Details in the bar; name (Title 3, 20 semibold, `TYPE-21`); app, duration, steps, start time; the full trace ID in monospace and selectable; a failure line (count, then the failed step and its error); a legend with each layer's glyph; **Timeline** (a 0 and total-duration scale, then one block per step: layer glyph, name, red and a glyph when failed, layer name and duration, and a bar); **Logs** oldest first with a severity tile, message, severity, layer and time to the millisecond.
- **Logs list**: search; "Show" (Debug, Info, Warn, Error) and "Written By" (All, Page, Host, Backend); a header ("N Logs", or "X of N Logs" when the level, writer, search or the 300 cap hides some); rows with a severity tile, message, severity, layer and app, and time.
- **Log** (detail): severity as the title (red for Error), layer, app and time; Message; Details (time, written by, app, trace, step); Attributes in name order; Show Trace, which says why it is unavailable for a log with no trace.
- **Try It**: a card saying what the probe does, a Run button (disabled with the reason while another runs), a Last Run card with the result and Show Trace; the detail column asks to run a probe.
- **Alert** (`MODAL-09` to `MODAL-13`): Render Error only; 270 wide, radius 14, Headline title, Footnote message, 44 buttons, Cancel leading.

**Never changes:** detail sections 24 apart (`LAYOUT-05`), a 50 pt bar with an inline Headline title (`NAV-07`), plain tint bar items (`NAV-10`), 44 pt rows with 16 pt insets, a failure always said in words, destructive and failing text in red.

**Flexes:** column widths (sidebar `min(280, max(200, w * 0.286))`, list `min(340, max(280, w * 0.34))`; 280 and 340 at the widest, shrinking toward 200 and 280; the overlay sidebar is 280; the 700 to 899 band keeps its fixed 360 list beside the detail); from 700 to 899 the sidebar hides behind a `sidebar.leading` button and opens over the list with a dim; below 700 the columns become a stack with back buttons, falling back to "Back" when the title would not fit (`NAV-09`).

**Selection rule** (`NAV-02`): Show Trace clears a search or Failed that would hide the trace, so the open trace is in the listed 100 (**Measured**; a trace older than the newest 100 stays unlisted, which is a limit of the cap). The selection survives refreshes; a trace the host dropped stays on screen as its last copy with a note, and a dropped log is replaced by an explanation (**Measured**).

**Colours** (**Measured**, composited over the real surface):

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on grouped | 18.82 | 17.01 |
| Secondary label on grouped / on row | 4.85 / 5.16 | 5.95 / 5.27 |
| Secondary label on expanded details / on the search field | 4.89 / 4.60 | 4.62 / 5.26 |
| Tint text on grouped / on row | 4.99 / 5.57 | 6.01 / 4.92 |
| Red text on grouped / on row | 4.83 / 5.38 | 6.03 / 4.94 |
| White on the selected-row tint fill | 5.57 | 5.31 |
| Layer bar Page / Host / Backend on the row | 5.57 / 6.04 / 4.72 | 4.92 / 3.96 / 7.01 |
| Layer against another layer (Page and Host, Page and Backend, Host and Backend) | 1.08, 1.18, 1.28 | 1.24, 1.42, 1.77 |
| Severity tile glyphs and tiles (4 severities, 2 appearances) | all ≥ 3 | all ≥ 3 |

The last two rows are why layers carry a glyph and a name as well as a colour.

| State | Why |
| --- | --- |
| Loading | A spinner and "Reading what was recorded", so a slow read is not mistaken for emptiness |
| Telemetry Unavailable | A reason and Try Again, which reads again behind the spinner; shown only when nothing is on screen, never as an empty list |
| Refresh failed | A red banner with Retry above the list; the list stays, so a blip does not erase the screen |
| No Traces Yet / No Logs | Names where traces come from (Try It) |
| No Matching Traces / No Matching Logs | Names the search text, the level and the writer so the cause is visible |
| Trace with failures | The failure line first, then the red step |
| Trace, step or log picked | Expands in place; a 3 pt bar and a bold name mark it |
| Trace no longer kept | The last copy stays, with a note; Copy Details says it used the window's copy |
| Log no longer kept | An explanation; the list is still there |
| Log with no trace | Show Trace unavailable, with the reason beneath it |
| Copied / refused / fallback | Toast; red banner with the clipboard sentence and Try Again, cleared when the person opens anything else; Copied with a note |
| Probe running | The button reads Running…; the other probes say another is running |
| Render Error alert | Says the page will fail on purpose and how to recover |

## Verify

**Self-test (Measured):** 178 checks pass. Defects found and fixed on the way: a failing-probe test expected 4 error logs when the sample has 3; a picked-row fill dropped red step names to 4.38 and 4.00 (below 4.5), so the fill was replaced by a bar; the warn tile was 2.2 to 1 and was darkened; a trace row's right column squeezed long call names, so durations and times moved onto the name and app lines. After the review: the Info and OK tiles were 2.62 to 1 against the dark row (the test had exempted Info), the red "Failed" status on opened details was 4.06 to 1, a copy refusal followed the person to other traces, and a trace that left the host's memory closed the detail. All are fixed and tested; five weak tests (one that could not fail, one that passed on a loose clause, a footer that was never checked) were rewritten.

**Live input:** not driven. Escape is bound to Cancel in the alert (Run Probe has no default-action shortcut yet) and was not exercised with real key events. The refresh timer and probe delay were never run.

**Layout (Measured by image):** window 1100×700 (the picked-log image is 1100×1150 so the expanded log is visible), iPhone 393×852, landscape 852×393, iPad mini 744×1133, iPad 11" 834×1194, iPad 13" 1032×1376, minimum 360×420, light and dark, with the sidebar overlay at 834. Every embedded image and a contact sheet of every state at 393 were viewed.

## External review

One read-only reviewer (Opus) was told not to read the shipped app (`src/`, `server/`, `openrpc.json`, `dist/`, `e2e/`). It ran the self-test, re-rendered four images (all byte-identical to the vault's, so they were produced by the current Swift) and viewed about 14. Its findings and what was done:

| Finding | Disposition |
| --- | --- |
| High: a log has no stable identity; the prototype uses array position, so a dropped log could silently turn the open log into another | Partly fixed: the engine now detects a missing log and shows "Log No Longer Kept" (tested). The real fix is a host-assigned log ID: **open**, flagged on the index and in the API proposal |
| High: failed reads were not modelled; Try Again only cleared a flag, so a refused read could look like "No Traces Yet" | Fixed: `fail`, `retry`, stale-failure discarding; a first read that fails says Unavailable (5 checks) |
| High: the copy-refusal banner stayed on other traces | Fixed: opening a trace, log or view clears it (tested) |
| High: layer glyphs were not in the legend, rows never named their layer, and the red outline on a failed bar adds nothing against the bar (1.00 to 1.42 to 1) | Fixed: legend shows glyph and name, each step line says its layer. Accepted: the outline stays as a redundant cue only; the red name, the glyph and the failure line carry the meaning |
| High: self-test overclaims (a check that cannot fail, a loose `or`, the cap footer, an Info exemption at 2.62 to 1, duplicated colour pairs) | Fixed or corrected; counts restated. Accepted: a few colour pairs still repeat a surface, so "82" counts checks, not distinct pairs |
| High: "Failed" in red on opened details was 4.06 to 1 in dark | Fixed: the status is plain label text |
| Medium: stacked identical banners, no Retry, refusal off-screen after scrolling | Fixed for stacking and Retry or Try Again. **Open:** the refusal sits at the top of the scroll, so it can be out of view; announcements for banners are specified, not built |
| Medium: the gone state threw away what the person was reading | Fixed: the last copy stays with a note; Copy says it used the window's copy |
| Medium: "the open item is always in its list" fails beyond 100; Show Trace right after a probe may land before the trace is read | Corrected: claim limited to the listed 100. **Open:** the probe trace arrives with the next read in the real product, which the prototype shortens |
| Medium: "3 things failed" without a cause | Fixed: the second line names the deepest failed step and its error |
| Medium: landscape and window images truncate names and counts; minimum logs screen was mostly filters | Fixed: intermediate list column 360 wide; filters now scroll with the list. **Accepted:** long names still truncate at the widest layout (Known limits) |
| Medium: API page inconsistent (`spans` as a number and a list; `truncated` without totals; layer and time formats differ from Copy Details) | Fixed: `spanCount`, `total` and `truncated`, lowercase layers and ISO times in both |
| Medium: handover claims (Return in the alert, `LAYOUT-04`, image size, hand-drawn controls) | Corrected above |
| Medium: logs header never said when the level or cap hid some | Fixed: "X of N Logs"; story 008 and 009 updated |
| Low: steps, spans and things used for one idea | **Open:** the stories say steps, the rows say spans (matching the platform's word); the index defines both |
| Low: Show Trace is a 50 pt filled button on the log detail but a row on the probe | Accepted: a single primary action on a detail is a filled button; the probe row is one of several rows |
| Low: "No Matching" messages dropped the search text or writer | Fixed |
| Low: the selected segment is 1.33 to 1 (light) and 1.91 to 1 (dark) against its track; the dark toast is 1.00 to 1 against the page | Accepted: same as the system segmented control and a shadowed toast; revisit at the port |
| Low: eight blue check tiles competed with the red ones | Fixed: neutral gray for a trace that succeeded |
| Low: vague criteria ("every few seconds") | Accepted: the interval is a tuning choice ([decision](../decisions/010-refresh-quietly-while-visible.md)) |
| Low: dead code | Removed |

After the fixes the self-test was re-run (178 passing) and every image was re-rendered with `scripts/capture.sh`.

## Consistency pass: the shared component sizes

A cross-app pass applied one component size spec to every app's prototype. The images are the only output that changed visibly; the stories and decisions are unchanged. Nothing here was compared with the shipped app.

| Finding | Disposition |
| --- | --- |
| The detail title was 22 semibold, off the ramp the other apps use and over `TYPE-21` | Fixed: 20 semibold (`T.title3`) in the trace and log details |
| Columns were 240 and 340 at most, outside the styleguide's 280 and 300 (`LAYOUT-10`, `LAYOUT-13`) | Fixed: sidebar `min(280, max(200, w * 0.286))`, list `min(300, max(220, w * 0.306))`. Side effect: more truncation in the list at 1100 (Known limits) |
| Segmented controls drew 40 tall (36 plus the well) with a 40 hit area, and scaled their labels to 11 pt | Fixed: drawn 32 (28 plus the 2 pt well), hit area 44 tall and vertical only so neighbours never overlap (`A11Y-01`, `A11Y-02`); labels stay 13 pt |
| Search field hit area was 36 and its clear button 44 by 36 | Fixed: field drawn 36 with a 44 hit area (`contentShape` inset by 4); clear button 44 by 44 |
| Detail sections were 20 apart | Fixed: 24 (`LAYOUT-05`), in both details and the Try It screen |
| Layer legend glyphs were 12 pt | Fixed: 13 pt, no text or glyph under 13 pt in the legend |
| Render Error alert was 280 wide | Fixed: 270, the UIKit alert width (`MODAL-09` to `MODAL-13`); its title now wraps to two lines at that width |
| The selected segment is 1.33 to 1 (light) and 1.91 to 1 (dark) against its well | Accepted as a standard-control limit (D1): no stroke or darker fill; recorded as measured lines in `--selftest`, not asserted |
| The failure banner keeps its 1 pt red-tinted stroke and Subheadline 600 action, where the shared banner is a 0.5 pt separator stroke and a Body 600 action | **Open, deviation from the spec:** the stroke is a redundant cue for failure (the glyph, the words and the colour already carry it) and is not a standard control, so it was left; the next pass can align it |
| The selected sidebar and list tile keeps a 1.5 pt white outline on the selected row | Superseded by the final pass below |

**Final consistency pass (content column, tile rings).**

| Finding | Disposition |
| --- | --- |
| The list column topped out at 300 and truncated call names and subtitles ("rpc ad…_item", "keychain · 5…") | Fixed: list `min(340, max(280, w * 0.34))` (the sidebar stays `min(280, max(200, w * 0.286))`, the overlay 280). At 1100 and 1032 wide the call name and subtitles now read "rpc add_…ain_item", "keychain · 5 spans"; the long name still truncates in the middle on one line. The 700 to 899 band is two columns, not three, and keeps its fixed 360 list |
| A selected trace or log row drew a 1.5 pt white ring round its tile | Fixed: the ring is removed; selection is the row highlight only. The `selected` parameter of `Tile` is gone |
| The failure banner keeps its 1 pt red-tinted stroke | Kept: it is a redundant cue for failure on a banner, not a contrast-only stroke on a standard control. The deviation from the shared banner's 0.5 pt separator stroke stays open |
| The red outline on a failed timeline bar | Kept: data (it marks a failed step), unchanged |

After the pass the self-test passes (178 checks). The recipe was proved first: all 132 committed images were reproduced byte-identically from the committed Swift, then the Swift changed and all 132 were re-rendered into this folder; git shows 18 modified (the wide, iPad and landscape screens with a selected row or a wider list) and the rest byte-identical because the change does not reach them. Viewed after: the main window light, the Logs window dark, iPad 13 dark; the phone and minimum images are unchanged and were viewed in the earlier pass. Nothing clips, wraps badly or overlaps.

No action in this app turns glyph-only at narrow widths: the only action is Copy Details, already a glyph in the bar. After the pass the self-test passes (178 checks) and all 132 images were re-rendered from the changed Swift. The recipe was proved first: every committed image was reproduced byte-identically from the committed Swift with the keys, size and appearance taken from its filename (for example `telemetry-window-light.png` is 1100 by 700 with `section:traces,trace:0,span:3`), then the Swift changed and all 132 were re-rendered. Viewed after the change: the main window in light and dark, the minimum size (360 by 420) before and after, the Render Error alert and the phone detail, and the minimum Logs screen; nothing clips or overlaps.

## Handoff specs

- **Layout:** `ui-split-view` with `sidebar`, `content` and `detail` slots (`LAYOUT-13`); one column below 700; the sidebar behind a button at 700 to 899.
- **Platform controls to use:** `ui-list variant="sidebar"` and `insetGrouped`, `ui-row` with `icon` and `icon-color` for tiles, `ui-section` with `footer-tone`, `ui-empty-state`, `ui-banner`, `ui-alert`, `ui-search-field`, a segmented control, and a native progress indicator. The waterfall is a custom view: one `ui-row`-like block per step with a bar. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `.searchable`, `.alert`, `Picker` with `.segmented`, `ProgressView`.
- **Keyboard and assistive technology (Judgement, untested):** Return runs the alert's default; Escape cancels it; arrow keys move through the sidebar, lists and timeline; Return or Space on a step or log opens and closes it; focus returns to the row after the details close; each timeline step is one element whose label reads name, layer, app, duration, start offset and "failed"; the bars are hidden from VoiceOver; the failure banner and copy results are announced; Dynamic Type must be adopted (`TYPE-02`) and the columns must collapse earlier at larger sizes.
- **Bars:** position and width are proportions of the trace's own duration; minimum drawn width 4 points so a 1 ms step is visible.
- **Refresh:** re-read on a timer while visible; number each read and apply only the newest; keep selection and scroll position; on a failure keep the data and show the banner.
- **UIKit mapping:** `NavBar` → `UINavigationBar`; the sidebar → a collection list in the sidebar appearance; `Section_` and `PickRow` → inset-grouped cells; `Tile` → the row's icon tile; `AlertView` → `UIAlertController`; `FilledStyle` → a filled `UIButton.Configuration`; `Segmented` → `UISegmentedControl`.

## Known limits and decisions needed

- **Long call names:** a call name wider than the list column truncates in the middle ("rpc add_…ain_item" at 1100 wide). The full name is in the detail. Should it wrap instead?
- **Caps:** 100 traces and 300 logs, with no paging. The window says when it is showing fewer.
- **Filters:** no time range, no app filter, no severity filter inside a trace ([story 018](../stories/018-narrow-a-trace-by-severity.md)).
- **Probe result on wide windows:** the result is in the list column; the detail column only asks to run a probe, even after a run.
- **Render Error:** kept with a confirmation; whether it belongs in the product is open.
- **Refresh interval:** specified as "every few seconds" and untested.
- **Layer colours:** only 1.08 to 1.77 to 1 apart; the design relies on glyphs and names, so a change that removes them would fail.
- **Trace level:** the data has a "trace" severity below debug; the window's Show control starts at Debug, so trace-level logs appear with Debug.
- **Page title in the bar:** the trace and log detail bars have no title, because the header below is the title.
- **Log identity:** the prototype identifies a log by its position; the real product needs a host-assigned log ID before links to a log or an agent `get_log` can be reliable.
- **Refusal banner position:** a refused copy shows at the top of the detail, so it can be scrolled out of view.
- **Hand-drawn controls:** see "How this was designed"; the port must use platform controls.
- **Contrast, standard control (measured, not asserted):** the selected segment of the segmented control is 1.33 to 1 (light) and 1.91 to 1 (dark) against its well, below the 3 to 1 of `COLOR-16`. No outline or darker fill is added: this is how Apple's own control looks (consistency pass D1). `--selftest` prints both numbers as `MEASURED known limit` lines and neither passes nor fails them. The app has no switch and no action bar, so no other standard control carries a contrast limit.
- **List column:** the column is back to 340 at the widest (shared rule `min(340, max(280, w * 0.34))`), so only the longest call names truncate, in the middle, on one line ("rpc add_…ain_item"); the full name is in the detail.
- **Contrast, tiles on the selected row (measured, not asserted):** with the ring gone, a tile against the selected row's fill is, light: failed trace and error 1.03, trace and debug 1.71, warn 1.15, info 1.00; dark: failed trace, error and info 1.88, trace and debug 1.85, warn 2.58 (all to 1). `--selftest` prints each as a `MEASURED known limit` line; none passes or fails. The glyph on each tile and the tile on an unselected row still pass 3 to 1.
- **Segment labels no longer scale:** the segmented control's labels stay at 13 pt (they used to shrink to 85%). At 360 wide all of Debug, Info, Warn, Error and All, Page, Host, Backend still fit; a longer label would truncate with an ellipsis.
- **Not tested:** live keyboard and pointer input, VoiceOver, Dynamic Type, the real clipboard, the refresh timer, iOS and iPadOS rendering.

## Related

- Story: [Browse traces](../stories/001-browse-traces.md)
- Story: [Find a trace](../stories/002-find-a-trace.md)
- Story: [Show only failed traces](../stories/003-show-only-failed-traces.md)
- Story: [Read a trace’s timeline](../stories/004-read-a-traces-timeline.md)
- Story: [See which layer a step ran in](../stories/005-see-which-layer-a-step-ran-in.md)
- Story: [Read a step’s details](../stories/006-read-a-spans-details.md)
- Story: [Read a trace’s logs](../stories/007-read-a-traces-logs.md)
- Story: [Browse logs](../stories/008-browse-logs.md)
- Story: [Filter logs by level and writer](../stories/009-filter-logs-by-level-and-writer.md)
- Story: [Find a log](../stories/010-find-a-log.md)
- Story: [Jump from a log to its trace](../stories/011-jump-from-a-log-to-its-trace.md)
- Story: [Copy details for a report](../stories/012-copy-details-for-a-report.md)
- Story: [Generate sample traces](../stories/013-generate-sample-traces.md)
- Story: [Stay current while reading](../stories/014-stay-current-while-reading.md)
- Story: [Recover when telemetry cannot be read](../stories/015-recover-when-telemetry-cannot-be-read.md)
- Story: [Know how long data is kept](../stories/016-know-how-long-data-is-kept.md)
- Story: [Narrow a trace’s logs by severity](../stories/018-narrow-a-trace-by-severity.md)
- Story: [Clear recorded telemetry](../stories/019-clear-recorded-telemetry.md)
- Decision: [Keep telemetry read-only](../decisions/001-keep-telemetry-read-only.md)
- Decision: [Sidebar, list and detail: three columns that collapse to a stack](../decisions/002-three-columns-that-collapse-to-a-stack.md)
- Decision: [Telemetry is kept in memory on the host](../decisions/003-telemetry-is-kept-in-memory-on-the-host.md)
- Decision: [A failure is said in words, counted, and coloured red](../decisions/004-a-failure-is-said-in-words-and-counted.md)
- Decision: [Bars share the trace’s own time line](../decisions/005-bars-share-the-traces-own-time-line.md)
- Decision: [Layers are named, and drawn with a glyph and a colour](../decisions/006-layers-are-named-and-drawn-with-a-glyph.md)
- Decision: [Filters belong to the window](../decisions/007-filters-belong-to-the-window.md)
- Decision: [Copy Details copies JSON and says what it did](../decisions/008-copy-details-is-json.md)
- Decision: [Ask before a probe breaks the page](../decisions/009-ask-before-breaking-the-page.md)
- Decision: [Refresh quietly while the window is visible](../decisions/010-refresh-quietly-while-visible.md)
