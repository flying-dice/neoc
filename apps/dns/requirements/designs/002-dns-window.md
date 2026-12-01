---
type: design
---

# DNS window

Design handover for the DNS window. The working prototype is [prototype/Dns.swift](../prototype/Dns.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through the swift-prototypes `scripts/capture.sh`); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Dns --selftest`, 190 checks, all passing, plus four contrast lines it reports without asserting) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md), the binding rulebook; rule IDs are cited as `NAV-05`, `LIST-03`... Its colours are the tokens in `tokens.css`, written out in the Swift.
2. The vault's stories, decisions and index. The product was learned from a one-time plain-language brief of the current app; the design was made from the vault, not from the shipped app, and differences from it are not defects.
3. The finished [Skills window](../../../skills/requirements/designs/002-skills-window.md) as the worked example of structure and depth, and Apple's guidance on [split views](https://developer.apple.com/design/human-interface-guidelines/split-views), [sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars), [sheets](https://developer.apple.com/design/human-interface-guidelines/sheets), [action sheets](https://developer.apple.com/design/human-interface-guidelines/action-sheets) and [toggles](https://developer.apple.com/design/human-interface-guidelines/toggles).

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering, and **live-window input**: the window was never opened and no key or pointer event was sent (several people share this machine's screen), so Return, Escape, Tab, focus rings, the 7-second Undo timer, the switch's "Working" delay and the field-error timing are written in the code and specified here but were not exercised. The prototype is a macOS app: text is set at the ramp's point sizes in the system font (the vos font, Inter, is not used). In `--render`, text fields and scroll views are static stand-ins because `ImageRenderer` cannot draw AppKit controls, so a placeholder looks like entered text in an image; the switch, spinner, segmented items, sheet and action sheet are hand-drawn so they render. The example log lines, the Docker version and Docker's wording for a taken port are the designer's examples, not captured from any system. Treat this as a well-checked proposal.

## Discover

**Objective** (from the [index](../index.md)): let a person who runs a home network name their machines and know at a glance whether the network is being answered; let an agent keep names current.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening DNS | Know whether the server answers | [See whether the server is answering](../stories/001-see-whether-the-server-is-answering.md) |
| The network's owner | Start and stop it without losing work | [Turn the server on and off](../stories/002-turn-the-server-on-and-off.md) |
| Someone checking names | See every name and address | [Browse names](../stories/003-browse-names.md) |
| Someone adding a machine | Name it, with a clear error when it is wrong | [Add a name](../stories/004-add-a-name.md) |
| Someone tidying | Remove a name, with a way back | [Delete a name](../stories/005-delete-a-name.md) |
| Someone whose network stopped resolving | Why, and a retry | [Recover when the server is not answering](../stories/006-recover-when-the-server-is-not-answering.md) |
| Someone tuning | Port, upstream servers, logging | [Change the port, upstream servers and logging](../stories/007-change-the-port-upstream-servers-and-logging.md) |
| Someone who backs out of a form | Not lose typing by accident | [Keep or discard unsaved typing](../stories/008-keep-or-discard-unsaved-typing.md) |
| Someone debugging | Read the log | [Read the server's log](../stories/009-read-the-servers-log.md) |
| Someone without a running Docker | See why, keep working | [Choose which Docker runs the server](../stories/010-choose-which-docker-runs-the-server.md) |
| Someone with many names | Narrow the list | [Find a name](../stories/014-find-a-name.md) |
| An agent | List, add, remove | [API proposal](001-agent-dns.md) |

**Context:** a VOS window from 360×420 up, light and dark, pointer, touch and keyboard. One person; no accounts.

**Conventions (Judgement):** the three-tier pattern of iPadOS Settings and Files, an inset-grouped list for settings, a form sheet for a short task, an action sheet for a choice about the person's own action, an Undo message for a quickly reversed delete.

## Define

Principles (Judgement):

1. Answer the first question first: is the network being answered? The server's status is the landing screen, and is also the sidebar's first row ([decision](../decisions/003-a-docker-refusal-is-a-state-not-an-error.md)).
2. Names are the person's work; the server is a throwaway. Nothing about the server's state may block or hide the names ([decision](../decisions/007-names-and-settings-stay-editable-without-docker.md)).
3. A problem is one sentence that says what to do, shown after the person has finished a field, never while typing.
4. A quickly reversed action runs at once and offers Undo; it does not ask ([decision](../decisions/009-the-switch-and-the-delete-button-do-not-ask.md)).
5. Status is never colour alone: a dot, and always its sentence.
6. Fewer columns at narrower widths, never fewer functions ([decision](../decisions/006-sidebar-list-detail-that-collapses-to-a-stack.md)).

| Criterion | Tied to | Result |
| --- | --- | --- |
| Status sentence for each state and warning titles and reasons | Stories 001, 006 | **Measured**, 12 checks |
| Switch: on, off, busy cannot be flipped, refused without Docker, names kept | Story 002 | **Measured**, 4 + part of 10 |
| Sort order, natural numbers, counts, siblings | Story 003 | **Measured**, 6 |
| Name rules (each sentence), address rules (IPv4, IPv6, leading zeros, spelling), duplicates, 500 limit, select after add, search cleared | Story 004 | **Measured**, 32 |
| Delete one address, names the address, Undo, no duplicate on Undo | Story 005 | **Measured**, 9 |
| Refusal is a state, Retry recovers | Story 006 | **Measured**, 6 |
| Port 1 to 65535, upstream list (split, repeats, order, nine refused, empty, bad entry named), save gating, revert, logging at once, older settings after a change | Story 007 | **Measured**, 24 |
| Discard asks only when something was typed | Story 008 | **Measured**, 5 |
| Log content with and without questions; no container | Story 009 | **Measured**, 4 |
| Docker address forms, refused connection, connect gating | Story 010 | **Measured**, 10 |
| Agent list, add, remove: normalising, duplicates, errors, state fields, open window follows | Stories 011 to 013 | **Measured**, 21 |
| Search by name or address, ignoring case | Story 014 | **Measured**, 6 |
| Text 4.5:1 on its real surface, glyphs and dots 3:1, both appearances | NFR Accessibility | **Measured**, 50 (table below); the standard switch and the selected tile are measured and reported, not asserted (Known limits) |
| Column widths: sidebar `min(280, max(200, w * 0.286))`, content `min(340, max(280, w * 0.34))`, never narrower than the 280 overlay below 900 | `LAYOUT-10`, `LAYOUT-13` | **Measured**, 3 |
| Row height at least 44, inset 16, bar 50, section radius 10 | `LAYOUT-03/04/14` | **Measured by image** |
| Every control reachable by keyboard; announcements; field-error timing in the live window | NFR Accessibility, story 004 | **Not tested** |
| The 2 second freshness | Story 015 | **Not tested** (the prototype has no host) |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | One long page with tabs; sidebar, list, detail | A tabbed page (the shape of a settings form) hides the names behind the server controls. The sidebar pattern keeps Overview, Names, Settings and Log one step apart, and puts a long list beside its detail. Reasoned, not built as a tab page. | Sidebar → list → detail ([decision](../decisions/006-sidebar-list-detail-that-collapses-to-a-stack.md)) |
| Overview and Log | Three columns with an empty third; one wide pane | They have no list. A third column would be empty. Built both; the wide pane reads better (Measured by image). | One wide pane with a readable 640 pt measure |
| Where status lives | Only on Overview; also in the sidebar row | The person asked "is it answering?" from any section. The sidebar row shows the sentence under its title at 900 and above; below that the sidebar is hidden and the sentence is one step away (**Reviewed**: an open limit). | Dot and sentence on the sidebar row |
| Status colours | Standard system green and orange; darker tokens | The system green fails 3:1 as a dot on white. The tokens pass in both appearances (**Measured**, table). The dot turns white on the selected row, where a coloured dot nearly vanishes (**Reviewed**, fixed). A status dot is the design's own mark, so it keeps the darker tokens; the switch is a standard control and uses the platform's own green (see Switch below). | Darker tokens for dots, white when selected |
| Switch | A darker green track and a thumb that holds 3:1; the iPadOS switch | The standard control is the safer promise to a person who knows it, so it is drawn as the platform draws it: system green when on, a plain grey track when off, no outline, a white thumb with its shadow, centred in its row. What that costs in contrast is measured and listed in Known limits, not hidden with a stroke or a darker fill. | The iPadOS switch, 51 by 31 in a 51 by 44 hit area |
| Server warning | A red banner at the foot; a card under the switch | The warning belongs to the switch it is about. A card with the title, Docker's reason and Retry sits directly under it. Built the card. | Card under the switch |
| Add a name | Inline row at the end of the list; form sheet | Two fields and a switch is a short task: a form sheet (`MODAL-18`). | Form sheet with Cancel, title, Add |
| Discard | Alert; action sheet | A choice about the person's own action: an action sheet, a popover at regular width. | Action sheet (popover wide) |
| Delete | Confirm; run at once with Undo | A confirmation on every delete slows tidying; Undo is the platform's way for a quickly reversed action. Reviewer cited `FEED-19`. | At once, message with Undo for 7 s and ⌘Z |
| Delete label | "Delete Name" always; changes with the number of addresses | With two addresses, "Delete Name" read as deleting both while only one goes (**Reviewed**). | "Delete This Address" when the name has others |
| Settings editing | One form with Save; a screen per setting | Saving remakes the server, so each setting is its own save ([decision](../decisions/008-each-setting-is-saved-on-its-own.md)); the logging switch acts at once. | A list, with an editor in the detail |
| Upstream servers | One comma-separated field; a list with Add Server rows | The field is faithful to the stories and was built; iOS's own DNS settings use rows (**Reviewed**). The preview list under the field shows what was understood. | Field plus preview; rows are an open question |
| Field errors | While typing; after leaving the field or Return | While typing shows an error for `1.1.1.1, 9` the moment the person starts the next address (`FORM-22`, **Reviewed**, fixed). | After Return or leaving the field |
| Tile colours | Meaningful (IPv4, IPv6); a hash palette | A colour that means nothing is decoration; the same tokens as Skills, with the glyph chosen by contrast (**Measured**, 18 checks). Three tiles share a brown today (**Reviewed**). | Hash palette, kept; see Known limits |

## The design

<img src="images/dns-window-light.png" width="720" alt="DNS at 980 by 640, light: the sidebar with Server and Configuration groups, the list of six names with tiles and addresses, and nas.home open with its record and what the server answers">
<img src="images/dns-window-dark.png" width="720" alt="The same window, dark">

<img src="images/dns-w-overview-window-light.png" width="720" alt="Overview, light: the Overview row selected in the sidebar with a white status dot, the switch, and the At a Glance summary">
<img src="images/dns-w-conflict-window-light.png" width="720" alt="The server wanted on but not answering: a warning card with Docker's reason, and Retry">
<img src="images/dns-w-settings-window-dark.png" width="720" alt="Settings, dark: the list of settings and the Upstream Servers editor with the servers it understood">
<img src="images/dns-w-up-error-window-light.png" width="720" alt="Upstream Servers with dns.google typed: one red sentence under the field, and Save unavailable">
<img src="images/dns-w-log-window-dark.png" width="720" alt="The Log, dark: container log lines in monospace">
<img src="images/dns-w-toast-window-light.png" width="720" alt="After deleting plex.home at fd00::12: a message at the foot names it and offers Undo">

<img src="images/dns-w-add-error-window-light.png" width="520" alt="New Name sheet with an address typed in the Name field: the name is red and one sentence says it goes in the other field">
<img src="images/dns-w-add-discard-window-dark.png" width="520" alt="Discard Changes popover under Cancel in the New Name sheet, dark">
<img src="images/dns-w-dockerdown-window-light.png" width="520" alt="Docker unreachable: an explanation that names and settings are kept, and an address field with Connect">
<img src="images/dns-w-mid-mid-dark.png" width="520" alt="820 points wide, dark: the sidebar opened over the list by its button, with a dim">

<img src="images/dns-ipad-11-dark.png" width="260" alt="iPad 11 inch portrait, dark: the list and the name share the width; the sidebar is behind a button">
<img src="images/dns-iphone-overview-light.png" width="200" alt="iPhone: Overview with the switch and At a Glance">
<img src="images/dns-iphone-older-light.png" width="200" alt="iPhone: Running with older settings, with a warning card">
<img src="images/dns-iphone-detail-dark.png" width="200" alt="iPhone: plex.home with its other address listed, dark">
<img src="images/dns-iphone-busy-light.png" width="200" alt="iPhone: Turning off, a spinner for the dot and the switch dimmed">
<img src="images/dns-iphone-add-discard-light.png" width="200" alt="iPhone: the discard action sheet over the New Name sheet">
<img src="images/dns-min-add-error-light.png" width="200" alt="Minimum 360 by 420: the New Name sheet with an error">

More states, each in light and dark (replace `light` with `dark`): [names list](images/dns-iphone-names-light.png), [empty](images/dns-iphone-empty-light.png), [search](images/dns-w-search-window-light.png), [a name with two addresses](images/dns-w-detail-multi-window-light.png), [a name that answers for everything under it](images/dns-w-detail-wild-window-light.png), [server off](images/dns-iphone-off-light.png), [loading](images/dns-iphone-loading-light.png), [Docker unreachable on a phone](images/dns-iphone-dockerdown-light.png), [refused Docker connection](images/dns-iphone-host-refused-light.png), [bad Docker address](images/dns-iphone-host-error-light.png), [port error](images/dns-w-port-error-window-light.png), [log with no container](images/dns-w-log-off-window-light.png), [add form](images/dns-w-add-window-light.png), [address error](images/dns-iphone-add-address-light.png), [landscape](images/dns-iphone-landscape-light.png), [minimum 360×420](images/dns-min-light.png), [minimum Overview](images/dns-min-overview-light.png).

**Screens.**

- **Sidebar** (`NAV-05`, `TYPE-13`): Large Title "DNS"; a Headline "Server" group with Overview (dot, title, status sentence) and Log; a Headline "Configuration" group with Names (count of names) and Settings; the chosen row a tint-filled pill.
- **Overview**: the switch row with the dot and sentence; the warning card when the server is wanted on but not answering (title, Docker's reason, Retry); At a Glance rows (Names, Port, Upstream Servers, Docker) that jump to their screens; a footer saying that names and settings are kept either way. With Docker unreachable: an empty state, and an Address field with Connect.
- **Names**: Add (`plus`) trails; search (`NAV-14`); a count ("6 names, 7 addresses"); rich rows on one inset-grouped card (tile, name, address, a note when it answers for everything under it); the open row a full-width tint row.
- **Name**: Copy Address in the bar; Record (name, address, type, every name under it); The Server Answers (the name, and `*.name` when set, each with its address); Also Answers With for other addresses of the same name; a red Delete button and a footer saying an address is changed by deleting and adding.
- **Settings**: Port and Upstream Servers (chevron rows), Log Every Question (a switch, at once), Docker (chevron) and Image. Each editor is in the detail with Save in the bar and a Revert row when changed.
- **Log**: a monospace card, selectable, with a footer saying how often it updates and what it lists.
- **New Name sheet, discard sheet, Undo message**: as in Develop.

**Never changes:** a 50 pt bar with an inline Headline title (`NAV-07`), plain tint bar items (`NAV-10`), Cancel leading and the confirming action trailing (`NAV-11`), 44 pt rows with 16 pt insets, one-sentence errors as footers, destructive items red.

**Flexes:** from 900 points the sidebar (200 to 280), list (280 to 340) and detail are all shown (Overview and Log use one wide pane in place of the last two); from 700 the sidebar hides behind a `sidebar.leading` button and opens over the list, 280 wide, with a dim; below 700 the columns become a stack with back buttons, falling back to "Back" when the title would not fit (`NAV-09`).

**Selection rule** (`NAV-02`): choosing an address of a name from Also Answers With opens it; deleting closes the detail; a record that an agent removes while it is open closes it; adding clears a search that would hide the new name (**Measured**).

**Colours** (**Measured**, composited over the real surface):

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on grouped | 18.82 | 17.01 |
| Secondary label on grouped / on row | 4.85 / 5.16 | 5.95 / 5.27 |
| Secondary label on the search field | 4.60 | 5.26 |
| Tint text on grouped / on row | 4.99 / 5.57 | 6.01 / 4.92 |
| Red text on grouped / on row | 4.83 / 5.38 | 6.03 / 4.94 |
| White on the selected-row tint fill (also the white dot) | 5.57 | 5.31 |
| Status dot on a row: on / warn / bad / off | 5.39 / 5.50 / 5.38 / 5.16 | 6.89 / 6.78 / 4.94 / 5.27 |
| Tile glyph on each of nine tiles | all ≥ 3 | all ≥ 3 |

The standard switch and the selected-row tile are not in this table: they do not reach 3:1, as Apple's own controls do not, and are listed as measured in Known limits.

| State | Why |
| --- | --- |
| Overview, answering | The default; the dot is green and the sentence says the port |
| Running with older settings | After a change while on, until the server is made again |
| Warning card | When wanted on and not answering: Docker's words if it gave any, otherwise a plain fallback; Retry |
| Turning off / Working | A spinner for the dot, the switch dimmed and disabled |
| Off | Names and settings are kept; the footer says so |
| Docker unreachable | Says so, says names are kept, offers a connection; the switch is not shown |
| Loading | "Asking Docker" with a spinner |
| Names empty | One empty state with Add Name |
| No results | Quotes the search so a typo is visible |
| Add form | Add unavailable until both fields are valid; the error appears after the field is left |
| Discard | Action sheet (popover wide): Discard Changes; Cancel or Escape keeps editing |
| Deleted | A message that names the address and offers Undo |
| Log, no container | "The server has no container. It writes here once it is turned on." |

## Verify

**Self-test (Measured):** 190 checks pass: 137 on behaviour, 3 on column widths, 50 on contrast and tiles; four more lines (the switch and the selected tile, light and dark) print `MEASURED known limit` and assert nothing. Defects found and fixed on the way: a log line read "7 addresss"; a Delete confirmation named only the name when two addresses existed; IPv6 spelled two ways was stored twice; a leading zero in an IPv4 part was accepted; an IPv6 address in the Name field got the characters error; the switch could be flipped during work; a saved change never showed the older-settings state.

**Live input:** not driven (see Not done). Shortcuts are in the code (Escape, Return, ⌘N, ⌘S, ⌘Z for Undo) and were not exercised.

**Layout (Measured by image):** window 980×640, 820×640 with the sidebar open, iPhone 393×852, landscape 852×393, iPad 11" 834×1194, minimum 360×420, light and dark. At 360 the Overview rows fit once their values were shortened to counts.

## External review

One read-only reviewer (Opus) was told not to read the shipped app. It read the vault and the Swift, and viewed 25 images, all newer than the Swift at the time. Findings and dispositions:

| Finding | Disposition |
| --- | --- |
| This page did not exist (broken links, no evidence labels or review) | Fixed: this page |
| Agent state lacked `current` and Docker reachability; add returned only `added: true` | Fixed: both fields, `add_record` returns the stored record, "The address is blank." added; tested |
| Addresses stored as typed (IPv6 twice); leading-zero IPv4; IPv6 in the Name field | Fixed: one spelling, leading zeros refused, redirect for both families; tested ([decision](../decisions/004-names-are-stored-in-one-form.md)) |
| Delete had no Undo and a vanishing message; label ambiguous for a name with several addresses | Fixed: Undo for 7 s with ⌘Z, names the address, "Delete This Address"; tested ([decision](../decisions/009-the-switch-and-the-delete-button-do-not-ask.md)). Keeping the message while the pointer is on it is specified, not built |
| The switch could be flipped during work; "older settings" never reached; errors not tied to leaving a field; Overview Connect bypassed gating; 2 second freshness unmodelled | Fixed and tested for the first three. Connect on Overview retries the Docker already chosen, so its gate differs on purpose (**accepted**). Freshness **open**: the prototype has no host |
| `checkHost` rejected real Docker forms, accepted port 99999, no refused-connection state | Fixed: `tcp://`, `ssh://`, `unix:///` and port range; a refused state is designed and rendered; tested |
| Selected-row status dot vanished into the blue; switch track not the kit's green | Dot fixed (white when selected). The switch track was a darker green so a white thumb held 5.39:1; the shared component pass replaced it with the platform's own green (below), and the lower contrast is listed in Known limits |
| Upstream field validated while typing; one field for up to eight values; gap above Revert | Fixed: validate after Return or leaving the field; the gap. Rows with Add Server **open** (product choice) |
| Stories disagreed (eighth status, switch disappears, sidebar status "from every section", freshness wording, no fallback text) | Fixed in stories 001, 002, 006, the Freshness NFR |
| Retry is a large filled button; "Retry" for older settings does not say what it does; the warning glyph and dot differ in tone | Size fixed by the shared component pass (below): Retry is a plain tint action, Body 600, 44 by 44, never the 50 pt filled button inside a card (`CTRL-05`). The label **open**: "Restart Server" is the likely fix; not built |
| Truncated "Upstream Servers" at 360; chevron mismatch between Settings and Names; popover has no arrow and covers fields; sheet is a card over a dim at compact width; the name appears four times; three address styles; sidebar 7 vs list 6; "records" in an error | Truncation, status truncation and 7 vs 6 fixed. The rest **accepted for the prototype** (a real popover has an arrow; chevrons only show on rows that push in the compact stack) or **open** as polish |
| Toast image showed a literal underscore and an impossible state; add-error placeholder looked like entered text; no renders for busy, a refused connection or nine servers | Toast and busy and refused renders fixed. The placeholder is a `--render` stand-in limit (stated above). A nine-server render **open** |
| "Asked in This Order" claimed an order; the cost of each remake was unstated | Fixed: heading removed, [decision](../decisions/011-query-order-is-not-promised.md) and [decision](../decisions/012-every-change-remakes-the-server.md) added |
| Live window gives no evidence for keyboard or VoiceOver | **Accepted** and stated as Not tested |

**Shared component sizes pass.** DNS was set to the cross-app component spec in one change (rule citations in the Sizes list below), with no live window and no event sent. Findings and dispositions:

| Finding | Disposition |
| --- | --- |
| Rows used 8 pt vertical padding and a 1 pt line gap; the server row was 56 high with 6 pt padding | Fixed: rows pad 10 and stack 2 apart, server row min 44 (`LAYOUT-03`); a two-line row renders about 60 |
| The Retry button was a 50 pt filled button inside a card | Fixed: a plain tint action, Body 600, 44 by 44 (`CTRL-05`) |
| The search clear button was 36 and the field hit 36 | Fixed: clear 44 by 44, the field hit area 4 pt larger on every side, so 44 tall (`A11Y-01`) |
| The sidebar glyphs had no font set and drew at the platform default of 13 | Fixed: 17 in a 24 frame, as the list rows (`TYPE-19`) |
| The switch had a darker on-colour, and a selected tile a white ring, both added for contrast | Removed: the standard iPadOS switch (system green on, plain grey off, no outline) and a plain tile on the selected row. The contrast they do not reach is measured and listed in Known limits, not hidden with a stroke |
| Columns were 200 to 260 and 320 to 360 | Fixed: sidebar `min(280, max(200, w * 0.286))`, content `min(300, max(220, w * 0.306))`, so at 980 the sidebar grows from 260 to 280, the list shrinks from 320 to 300 and the detail stays about 400. Superseded by the final pass below |
| At 700 to 899 the sidebar overlay (280) lay over the detail's left edge once the list became 251 wide: the card looked cut | **Deviation from the spec, on purpose:** below 900 the list is never narrower than the 280 overlay, so the overlay covers the list exactly. Measured (3 checks) and seen in the 820 image |
| With the 300 list, "Upstream Servers" was cut in the middle in the default Settings image (the row spent 56 pt on gaps) | Fixed: a row gives 12 from glyph to text and 8 before the value and the chevron, and the title keeps its room while the value gives way. Checked at 700 wide (list 280), 820, 900 and 980: the title fits everywhere; at 900 and below the Docker value ("This machine") is shortened at its end, as a list value is |

### Final consistency pass

Two user-approved decisions were applied to every app. Disposition for DNS:

| Finding | Disposition |
| --- | --- |
| Content column `min(300, max(220, w * 0.306))` was too narrow for dense lists | **Fixed**: `min(340, max(280, w * 0.34))` (`LAYOUT-10`, `LAYOUT-13`): 333 at 980, 340 from 1000, 280 at 700 to 823. Names, addresses and "Also *.name" lines fit; no row wrapped or broke. At 980 the detail is 366 (was 400), and the self-test's detail check now asks for 360 |
| White ring on the tile of the selected row | **Already gone** in the shared component pass; the unused `selected` parameter of `IconTile` is removed so the ring cannot return. The contrast stays **Measured** in Known limits |
| Row spacing tightened so "Upstream Servers" was not cut at 300: can it go back? | **Nothing to relax.** Vertical spacing was already the standard 10 pad and 2 gap; what was tightened is only the horizontal gaps (12 glyph to text, 8 before value and chevron), which are the list's standard gaps. With the 340 column "Upstream Servers" and "This machine" both fit in full at 980 and 820, so the title no longer depends on them, but they stay as they are |

The self-test still passes all 190 checks (the column-width check now states the new values). Before changing the Swift the recipe was proved by re-rendering all 150 committed images byte-identical; then every image was re-rendered from the changed Swift into `designs/images/` (30 changed, 120 identical because the column width does not show in single-column phone and minimum images or in sheets over them).

## Handoff specs

- **Layout:** a split view with `sidebar`, `content` and `detail` slots (`LAYOUT-13`); Overview and Log use one wide pane; the sidebar behind a button at 700 to 899; one column below 700.
- **Sizes (Measured by the self-test and the images; rules in brackets):**
  - Columns (`LAYOUT-10`, `LAYOUT-13`): sidebar `min(280, max(200, w * 0.286))`; list `min(340, max(280, w * 0.34))` (the shared content width; never under 280, so the 280 overlay covers it below 900); detail the rest, 366 at 980; one column below 700. Detail content readable to 640 on Overview.
  - Bar and title (`NAV-07`, `TYPE-08`): bar 50 with the title centred in it, items 44 by 44, glyphs 19, text items Body 17, the confirming item Body 600. Large Title 34 bold at leading 24, 4 above the first sidebar header (`TYPE-07`). Sidebar header Headline 17 semibold, h24, top 22, bottom 4 (`TYPE-13`).
  - Rows (`LAYOUT-03`, `LAYOUT-04`): min 44, h16, v10, glyph 17 in a 24 frame, 12 to the text, 8 before the value and before the chevron, 2 between lines; hairline 0.5 from 52 after a glyph, 57 after the 29 tile, 16 with none. Sidebar row min 44, pill inset 12, glyph 17 in 24, 10 to the title, two-line Overview row v10 (`NAV-05`, `LIST-05`). Key column 112, form label column 96 (`FORM-05`).
  - Controls: search field drawn 36, radius 10, hit 44 (4 added each side), clear button 44 by 44 (`A11Y-01`); switch 51 by 31 in a 51 by 44 hit area, system green on, plain `fill` grey off, no outline (`CTRL-07`, `CTRL-08`); Retry a plain tint action, Body 600, 44 by 44 (`CTRL-05`); the empty state's single action stays the 50 pt filled button (`CTRL-02`); no segmented control or action bar in DNS.
  - Tiles, cards and feedback: tile 29, radius 6, glyph 14 semibold, no ring on the selected row; grouped card radius 10, margin 16, sections 24 apart, page padding h16 t8 b24 (`LAYOUT-02`, `LAYOUT-05`); banner radius 14, padding 14; toast 44 high, radius 14, 24 above the foot (`FEED-16`, `FEED-18`); log text mono 13, lines 2 apart; sheet `min(540, w - 32)` wide, radius 14, bar 50, sections 24 apart (`MODAL-16`, `MODAL-18`); discard action sheet a 280 popover with 44 rows, compact up to 360 with 56 rows (`MODAL-14`, `MODAL-15`); state dot 10 in a 24 frame (`COLOR-18`).
  - Smallest text is Footnote 13; nothing is set below it (`TYPE-04`).
- **Platform controls to use:** `ui-list variant="sidebar"` and `insetGrouped`, `ui-row` with `icon`, `ui-section` with `footer-tone="error"`, `ui-switch`, `ui-search-field`, `ui-action-sheet` (a popover at regular width), a form sheet for New Name, `ui-empty-state`. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `.searchable`, `Toggle`, `.sheet`, `.confirmationDialog`.
- **Keyboard and assistive technology (Judgement, untested):** Return adds or saves; Escape cancels and means Keep Editing in the discard popover; ⌘N adds a name; ⌘S saves a setting; ⌘Z undoes a delete; arrow keys move through the sidebar and list; focus goes to the Name field when the sheet opens and returns to its button when it closes; add, delete, save and Docker results are announced; the status sentence is the switch's description; each field error is that field's description; the Undo message stays while the pointer or focus is on it (`A11Y-20`). The log's text is selectable.
- **Editing fields:** names, addresses and Docker addresses are identifiers: no auto-capitalisation, correction or smart punctuation (`FORM-10`). A field's error appears after Return or when it loses focus.
- **UIKit mapping:** `NavBar` → `UINavigationBar`; the sidebar → a collection list in the sidebar appearance; `Section_` and `Row` → inset-grouped cells; `SwitchView` → `UISwitch`; `ActionSheet` → `UIAlertController` (a popover at regular width); `FilledStyle` (the empty state's action only) → a filled `UIButton.Configuration`; Retry → a plain `UIButton`.

## Known limits and decisions needed

- **The standard switch** is drawn as iPadOS draws it, with no outline and no darker fill, so it does not reach 3:1 (`COLOR-16`). **Measured** by the self-test (it reports, and asserts nothing): the on track (system green) on its row is 2.22:1 light and 6.89:1 dark; the white thumb on the on track is 2.22:1 light and 2.02:1 dark; the off track on its row is 1.27:1 light and 1.52:1 dark. The thumb position, the "On" and "Off" value and the status sentence carry the state.
- **The selected-row tile** has no ring, so its edge against the tint fill is, **measured**, 1.01 to 2.63 (light) and 1.05 to 3.53 (dark) over the nine tiles. The row is also selected by its tint fill and white text. The self-test prints this as a `MEASURED known limit` line, not a pass or a fail.
- **The detail column is 366 at 980 pt** (it was about 400 with the 300 list), and about 336 at 900, because the content column is now the shared `min(340, max(280, w * 0.34))`. Record rows, cards and footers still fit; the detail check in the self-test now asks for 360.
- **Kept token departures:** `--label-secondary` at 0.75 and the Increase Contrast red and blue stay (the repo's own); the status dots and their darker green stay, as they are the design's own marks and not a standard control.
- **Status when the sidebar is hidden** (below 900 points): the sentence is one step away, not visible from Names or Settings. Decide whether the Names and Settings bars should carry a small status.
- **Retry** is now a plain tint action in the card; whether it should say "Restart Server" is open.
- **Upstream servers** are one field with a preview; a list with Add Server rows may suit people better.
- **A name's addresses** are one row each; grouping by name is open.
- **Port:** the design does not warn about a port other than 53 or below 1024.
- **Restart cost:** every change makes the server again, with a gap in answers; the length of the gap is not designed or measured.
- **Tile colours** mean nothing and three share a brown.
- **Nine upstream servers** (the refused list) was not rendered.
- **Not tested:** live keyboard, pointer, focus ring, VoiceOver, Dynamic Type, real device, the 7-second Undo and the busy delay.

## Related

- Story: [See whether the server is answering](../stories/001-see-whether-the-server-is-answering.md)
- Story: [Turn the server on and off](../stories/002-turn-the-server-on-and-off.md)
- Story: [Browse names](../stories/003-browse-names.md)
- Story: [Add a name](../stories/004-add-a-name.md)
- Story: [Delete a name](../stories/005-delete-a-name.md)
- Story: [Recover when the server is not answering](../stories/006-recover-when-the-server-is-not-answering.md)
- Story: [Change the port, upstream servers and logging](../stories/007-change-the-port-upstream-servers-and-logging.md)
- Story: [Keep or discard unsaved typing](../stories/008-keep-or-discard-unsaved-typing.md)
- Story: [Read the server's log](../stories/009-read-the-servers-log.md)
- Story: [Choose which Docker runs the server](../stories/010-choose-which-docker-runs-the-server.md)
- Story: [Find a name](../stories/014-find-a-name.md)
- Story: [See changes made elsewhere](../stories/015-see-changes-made-elsewhere.md)
- Decision: [Names and settings outlive the server](../decisions/002-names-and-settings-outlive-the-server.md)
- Decision: [A Docker refusal is a state, not an error](../decisions/003-a-docker-refusal-is-a-state-not-an-error.md)
- Decision: [Names are stored in one form](../decisions/004-names-are-stored-in-one-form.md)
- Decision: [Only address records](../decisions/005-only-address-records.md)
- Decision: [Sidebar, list and detail that collapse to a stack](../decisions/006-sidebar-list-detail-that-collapses-to-a-stack.md)
- Decision: [Names and settings stay editable without Docker](../decisions/007-names-and-settings-stay-editable-without-docker.md)
- Decision: [Each setting is saved on its own](../decisions/008-each-setting-is-saved-on-its-own.md)
- Decision: [The switch does not ask, and Delete offers Undo instead of asking](../decisions/009-the-switch-and-the-delete-button-do-not-ask.md)
- Decision: [An address is changed by deleting and adding](../decisions/010-an-address-is-changed-by-deleting-and-adding.md)
- Decision: [The product does not promise the order upstream servers are asked](../decisions/011-query-order-is-not-promised.md)
- Decision: [Every change remakes the server](../decisions/012-every-change-remakes-the-server.md)
