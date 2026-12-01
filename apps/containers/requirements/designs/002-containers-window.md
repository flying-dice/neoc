---
type: design
---

# Containers window

Design handover for the Containers window. The working prototype is [prototype/Containers.swift](../prototype/Containers.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through the swift-prototypes `capture.sh`); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Containers --selftest`, 193 checks, all passing, plus the MEASURED known-limit lines) or a render produced it. “Measured (image)” means read off a render by eye or by pixel, not computed. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer’s reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; rule IDs are cited as `NAV-05`, `LIST-03` and so on. Its colours are the tokens in `tokens.css`, written out in the Swift.
2. The vault’s stories, decisions and index, grounded in the owner’s brief.
3. Apple’s guidance, fetched with Sosumi: [Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars), [Split views](https://developer.apple.com/design/human-interface-guidelines/split-views), [Lists and tables](https://developer.apple.com/design/human-interface-guidelines/lists-and-tables), [Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets), [Alerts](https://developer.apple.com/design/human-interface-guidelines/alerts), [Switches](https://developer.apple.com/design/human-interface-guidelines/toggles), [Progress indicators](https://developer.apple.com/design/human-interface-guidelines/progress-indicators).

Where the repo departs from Apple on purpose (pre-Liquid Glass look, accessible red and blue), the repo wins. The sibling vault [Skills](../../../skills/requirements/designs/002-skills-window.md) set the house structure and visual style that this one follows.

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering, a real Docker. The engine in the Swift file simulates Docker (sample containers, a port clash, an image that cannot be pulled, a Dockerfile that fails), so none of the Docker behaviour here has been checked against a real daemon. The prototype is a macOS app: text is set at the ramp’s point sizes in the system font (the vos font, Inter, is not used). In `--render`, text fields, the Dockerfile editor, switches, spinners and scroll views are static stand-ins because `ImageRenderer` cannot draw AppKit controls, so images show layout, not live editing; switches, the spinner, the segmented control, sheets and dialogs are hand-drawn so they render. **Live-window pointer and keyboard input was not driven**: no window was opened and no key event was sent. Treat this as a well-checked proposal.

Every image was rendered from the current Swift. Each state was looked at in at least one appearance; the other appearance comes from the same code and was looked at for a sample.

The design was made from the vault, the styleguide and the owner’s brief, not from the shipped app.

## Discover

**Objective** (from the [index](../index.md)): let a person see what Docker is running and change it with confidence, in a few taps, and let an agent look and restore a service without being able to destroy anything.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening Containers | See what runs, by stack, with state | [Browse containers](../stories/001-browse-containers.md) |
| Someone with many containers | Narrow the list | [Find a container](../stories/002-find-a-container.md) |
| Someone debugging | Read logs and details | [Read logs](../stories/003-read-logs.md), [Inspect a container](../stories/004-inspect-a-container.md) |
| Someone restoring a service | Start, stop, restart | [Start, stop and restart a container](../stories/005-start-stop-restart.md), [Manage a stack](../stories/006-manage-a-stack.md) |
| Someone running something new | Create, edit, duplicate, remove | [Create](../stories/007-create-a-container.md), [Edit](../stories/008-edit-a-container.md), [Duplicate](../stories/009-duplicate-a-container.md), [Remove](../stories/010-remove-a-container.md), [Validate](../stories/011-validate-the-container-form.md) |
| Someone managing what Docker holds | Images, recipes, volumes, networks | [Images](../stories/012-browse-and-pull-images.md), [Prune](../stories/013-remove-and-prune-images.md), [Recipes](../stories/014-build-from-recipes.md), [Volumes](../stories/015-manage-volumes.md), [Networks](../stories/016-manage-networks.md) |
| Someone whose Docker is down or elsewhere | A way out | [Unreachable](../stories/017-docker-unreachable.md), [Another Docker](../stories/018-choose-another-docker.md) |
| Anyone hit by a refusal | Docker’s words | [See why something failed](../stories/019-see-failures.md) |

**Context:** a VOS window from 360 by 420 up, light and dark, pointer, touch and keyboard. The same container may be changed by a terminal or an agent while the window is open ([Stay current](../stories/020-stay-current.md); not prototyped).

## Define

Principles (Judgement):

1. Browse by kind or stack, compare in a list rich enough to choose from, then inspect ([decision](../decisions/005-sidebar-list-inspector-that-collapses.md)).
2. State is a shape and a colour, and the status is always written out.
3. The frequent, reversible act (start, stop) is one tap; the destructive one asks once and says what stays ([start/stop](../decisions/009-start-and-stop-from-the-row.md), [confirm](../decisions/004-confirm-destructive-actions-once.md)).
4. An error is one sentence under the group it is about; Docker’s words go in a banner ([decision](../decisions/008-field-errors-beside-the-field.md)).
5. Docker being down is a screen, not a failure ([decision](../decisions/002-unreachable-docker-is-a-state.md)).
6. Fewer columns at narrower widths, never fewer functions (`LAYOUT-11`).

| Criterion | Tied to | Result |
| --- | --- | --- |
| Browse: sort, stacks, counts, port de-duplication, state meaning | Story 001 | **Measured**, 7 checks |
| Search by name or image | Story 002 | **Measured**, 2 |
| Logs kept for a stopped container; values hidden and re-hidden | Stories 003, 004 | **Measured**, 3 |
| Start, stop, restart, resume; a port clash is refused in Docker’s words | Story 005 | **Measured**, 6 |
| Stack start and stop in dependency order, a part-way failure names the container, remove, volumes stay, returns to All | Story 006 | **Measured**, 9 (the order is simulated from declared dependencies) |
| Create: name made up, Start Now off, nothing left behind on a refused start or pull, image pulled, a refusal names what was being created | Story 007 | **Measured**, 9 |
| Edit as recreate; keeps stack; asks first; IPv4 and IPv6 ports are one row | Story 008 | **Measured**, 8. “Restore on failure” is **Judgement**: the simulation puts back a saved copy, which real Docker cannot do ([decision](../decisions/003-edit-recreates-and-warns.md)) |
| Duplicate: copy names, host ports cleared, not started, mounts kept | Story 009 | **Measured**, 5 |
| Remove: running refused, force, missing | Story 010 | **Measured**, 4 |
| Form validation, every rule, row naming, blank rows, hidden retries, only the field at fault red | Story 011 | **Measured**, 33 |
| Images: guarded removal, pull sentences, an image in use is never pruned even after its tag moved | Story 012 | **Measured**, 9 |
| Prune: only dangling, freed space | Story 013 | **Measured**, 2 |
| Recipes: sentences, build moves the name, failure moves nothing, remove keeps images, one build at a time | Story 014 | **Measured**, 8 |
| Volumes and networks: refusals name the users; prune lists; subnet and gateway | Stories 015, 016 | **Measured**, 13 |
| Docker unreachable: remove, recreate, image and network actions refused with the reason | Story 017 | **Measured**, 3. “The window returns by itself when Docker does” is **Not tested** |
| Address forms and the bad-address sentence | Story 018 | **Measured**, 3 |
| Failures: a newer replaces an older; success does not clear | Story 019 | **Measured**, 2 |
| Text ≥ 4.5:1 on its surface; state glyphs, icons, tile glyphs ≥ 3:1; both appearances (switch and segmented control: platform controls, measured and reported under Known limits) | Accessibility and contrast NFRs | **Measured**, 54 asserted checks; switch and segmented-control ratios are MEASURED lines, not asserted (Known limits) |
| Row height ≥ 44, inset 16, bar 50, switch 51×31 in a 44 pt cell, ending 16 from the row edge and centred vertically in the row (`CTRL-07`, `CTRL-08`), rich rows 10 pt above and below with 2 pt between lines, action buttons 34 pt drawn with a 44 pt hit area (`CTRL-05` medium) | `LAYOUT-03/04/14`, `A11Y-01`, `CTRL-05` | **Measured (image)** |
| Refresh within about a second; logs every 2 seconds; spinner and meter animate; a build log that streams (the Building state is a static scripted state; builds finish at once) | Stories 020, 003, 014 | **Not tested** (static stand-ins) |
| Segmented control drawn 32 pt tall (28 pt segments in a 2 pt well, Apple’s height), search field drawn 36 pt, both with a 44 pt tall hit area added above and below and taken back out of the layout so neighbouring hit areas do not overlap (`A11Y-01`, `A11Y-02`), the clear button 44 × 44; chevrons use the tertiary label colour and the selected segment has no outline, both as Apple draws them | `A11Y-01`, `CTRL-05` | **Measured (image)**; the segment’s ratio is a MEASURED known limit |
| Keyboard reach, announcements, focus order | Accessibility NFR | **Not tested** |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | A tabbed list; sidebar and a detail; sidebar, list and inspector | The first two were reasoned only. A stack, an image and a volume each need a list and something to act on, and side by side the list stays while an inspector changes. | Sidebar → list → inspector |
| What the sidebar holds | Kinds only; kinds and stacks | A stack is the unit people start and stop, so it earns a place beside Images, Volumes and Networks. Counts show where things are. The Docker in use sits at the foot, where Settings-style choices live. | All Containers, Stacks, Resources, Docker at the foot |
| The container row | One line; name and status; name, image and status, and ports | Built: a state glyph, the name, the status on its own line (it was cut off when it shared a line with the image), then the image and ports. Names alone do not tell a web server from a database. | Name, status, image and ports (`LIST-03`) |
| State | Colour dot only; dot plus status text; distinct glyphs | A dot of colour fails colour-blind users and is the only cue. Glyph shapes plus the written status. | Five glyphs and text (`A11Y` colour rule) |
| Start and stop | A button; a switch; a menu | A switch shows state a second way and is one tap. Built as a hand-drawn switch (51×31 in a 44 pt cell), centred vertically in the row, 16 pt from the edge. A paused container’s switch is off and Start resumes it. At narrow widths the chevron wins ([decision](../decisions/009-start-and-stop-from-the-row.md)). | Switch when wide; inspector when narrow |
| Switch look | The stock iPadOS switch; an outlined, darkened one | The stock switch: system green on, plain grey off, no outline, the thumb with its normal shadow, the same on a selected row (`CTRL-07`, `CTRL-08`). It does not reach 3:1 on a white row; that is the platform’s own contrast, reported under Known limits and not worked around. | Stock look (**Measured**) |
| The inspector’s actions | A toolbar of icons; a menu; a row of labelled buttons | One row of medium (34 pt) buttons, one size for the set (`CTRL-05`, `CTRL-03`), Remove red and last. A button is a 14 pt glyph with a 13 pt regular label beside it when every label fits the column (first at 8 pt side padding, then tightened to 6 pt padding and 4 pt gaps), and a glyph alone, 44 pt wide, when they still do not; the name stays on the button for VoiceOver and the pointer help. A menu hides the most-used act. | Compact row, labelled where it fits |
| Logs and details | Both stacked; separate screens; a segmented control | A segmented control (drawn 32 pt, 44 pt to hit) keeps both one tap away and the logs first. | Logs and Details |
| Environment values | Shown; hidden until shown | [Decision](../decisions/010-environment-values-hidden-until-shown.md). | Dots, with Show Values |
| Where the container form lives | A sheet; a full-window cover | Apple: prolonged entry suits a full-screen presentation, short tasks a form sheet (`MODAL-18/23`). The form has ten groups. | Full-window cover; sheets for short tasks |
| Form rows | A grid with several fields per row; one field per row | A port has four values; on a phone they cannot sit in one row at 17 pt. One field per row with a label reads at every width. It makes the form long. | One field per row, grouped, with Remove per set |
| Edit warning | In the footer only; at Save only; both | The cost is invisible, so it is said where the person reads and again at Save ([decision](../decisions/003-edit-recreates-and-warns.md)). | Both |
| Secrets in the form | Plain; dots with a reveal | The first build showed environment values in plain text on Edit and Duplicate, against decision 010 (**Reviewed**). | Dots in the form, with Show Values |
| Dangerous actions | One dialog style; an alert for each; a sheet for the options | The container’s two options need switches, so a sheet; the rest are plain questions, so alerts (`MODAL-12`). | Sheet for container and image; alerts for the rest |
| Docker unreachable | A banner over empty lists; a dedicated screen | [Decision](../decisions/002-unreachable-docker-is-a-state.md). | Dedicated screen |
| Errors | A banner for everything; beside the field | [Decision](../decisions/008-field-errors-beside-the-field.md); the house rule that app forms follow iPadOS: footer errors and a gated button. | Footers for values, a banner for Docker |
| Narrow widths | Three columns always; hide the sidebar; stack | Same collapse the sibling Skills vault settled. | Three at ≥900, sidebar behind a button 700–899, stack below 700 |
| Progress | A spinner; a meter | A pull has a known fraction, so a meter with a percentage; a start has none, so a spinner. | Meter for pull, spinner for busy |

## The design

<img src="images/containers-window-light.png" width="720" alt="Containers at 980 by 640, light: the sidebar with All Containers, the shop stack chosen, Images, Volumes and Networks; the shop stack list with Start, Stop, Restart and Remove above four containers with state glyphs and switches; shop-web-1 open on its logs">
<img src="images/containers-window-dark.png" width="720" alt="The same window, dark">

<img src="images/containers-window-details-light.png" width="520" alt="The Details tab, light: Run, Ports and Mounts groups for shop-web-1">
<img src="images/containers-window-images-dark.png" width="520" alt="Images, dark: a pull field, the image list with usage counts and the nginx image open with Used by">
<img src="images/containers-window-pull-light.png" width="520" alt="A pull in progress, light: the field and a meter reading Pulling alpine:3.20 at 62 percent, the Pull button dimmed">
<img src="images/containers-window-recipe-failed-dark.png" width="520" alt="A recipe whose last build failed, dark: Build, Edit and Remove, Docker’s failure words in a banner, and the Dockerfile">

<img src="images/containers-window-volumes-light.png" width="520" alt="Volumes, light: four volumes with usage, shop_db-data open with its data location and the container that uses it">
<img src="images/containers-window-networks-light.png" width="520" alt="Networks, light: five networks, shop_default open with subnet, gateway and the four containers on it; Docker’s own networks have no Remove">
<img src="images/containers-window-form-errors-dark.png" width="520" alt="The container form with several mistakes, dark: each group has one red sentence under it, and Create is unavailable">
<img src="images/containers-window-recreate-light.png" width="520" alt="Editing adminer, light: the form behind an alert asking Recreate adminer, with the cost stated and Cancel and a red Recreate">

<img src="images/containers-window-remove-light.png" width="520" alt="Remove Container sheet, light: Remove While Running on, Remove Anonymous Volumes off, a note that Compose makes it again">
<img src="images/containers-window-stackremove-dark.png" width="520" alt="Remove shop alert, dark: removes its 4 containers and its network, volumes stay">
<img src="images/containers-window-banner-light.png" width="520" alt="A refusal in a banner at the top of the window, light: Couldn’t start redis-dev, then Docker’s words, with a Dismiss button">
<img src="images/containers-window-down-light.png" width="520" alt="Docker is not reachable, light: one screen with the reason, an Address field showing This Mac, and Connect">
<img src="images/containers-window-down-bad-dark.png" width="520" alt="A bad address, dark: the address field on the unreachable screen holds docker.local in red with the sentence The address is not one Docker can be reached at, and Connect is dimmed">
<img src="images/containers-window-empty-dark.png" width="520" alt="No containers, dark: the list says so and offers New Container; the sidebar has no Stacks group">
<img src="images/containers-window-newnetwork-error-light.png" width="520" alt="New Network sheet, light: a gateway outside the subnet, with one red sentence">
<img src="images/containers-window-recipe-error-dark.png" width="520" alt="New Recipe sheet, dark: a duplicate image name, with one red sentence, and the Dockerfile">

<img src="images/containers-ipad-11-light.png" width="260" alt="iPad 11 inch portrait, light: the sidebar is hidden behind a button; the list and the inspector share the width">
<img src="images/containers-ipad-11-sidebar-dark.png" width="260" alt="The same size with the sidebar shown over the list, dark">
<img src="images/containers-iphone-sidebar-light.png" width="200" alt="iPhone: the sidebar as the first screen of a stack, with chevrons">
<img src="images/containers-iphone-list-dark.png" width="200" alt="iPhone: all containers, dark, with chevrons and no switches">
<img src="images/containers-iphone-light.png" width="200" alt="iPhone: shop-web-1 logs with a back button to shop">
<img src="images/containers-iphone-details-dark.png" width="200" alt="iPhone: the Details tab, dark">
<img src="images/containers-iphone-busy-light.png" width="200" alt="iPhone: two rows busy, each showing a spinner where the chevron was">
<img src="images/containers-iphone-images-light.png" width="200" alt="iPhone: the image list with a pull field above it">
<img src="images/containers-iphone-form-filled-light.png" width="200" alt="iPhone: the container form filled in">
<img src="images/containers-iphone-edit-secrets-light.png" width="200" alt="iPhone: editing shop-api-1, light: environment values are dots, with a Show Values row, and Remove at the top of each variable">
<img src="images/containers-iphone-dup-light.png" width="200" alt="iPhone: Duplicate shop-db-1, light: a copy name filled in and the password value as dots">
<img src="images/containers-min-newnetwork-dark.png" width="200" alt="Minimum: the New Network sheet is taller than the window, dark; it is clipped here and scrolls in the live window">
<img src="images/containers-iphone-form-refused-dark.png" width="200" alt="iPhone: a Docker refusal in a banner at the top of the form, dark, with the values kept">
<img src="images/containers-iphone-remove-light.png" width="200" alt="iPhone: the Remove sheet at the top">
<img src="images/containers-min-light.png" width="200" alt="Minimum 360 by 420, light: an inspector with five actions in one row">
<img src="images/containers-min-list-dark.png" width="200" alt="Minimum, list, dark">
<img src="images/containers-min-form-new-dark.png" width="200" alt="Minimum, the New Container form, dark">

More states, each in light and dark (replace `light` with `dark`): [landscape](images/containers-iphone-landscape-light.png), [iPad mini](images/containers-ipad-mini-light.png), [iPad 13″](images/containers-ipad-13-light.png).

**Screens.**

- **Sidebar** (`NAV-05`, `TYPE-13`): Large Title; All Containers; a Headline “Stacks” group with each stack and its count; a Headline “Resources” group (Images, Volumes, Networks); at the foot the Docker in use and Choose Another Docker…. The chosen row is a tint-filled pill.
- **Container list** (`LIST-03`, `LAYOUT-03/04`): the title is the stack or All Containers; New Container (`plus`) trails; search under it; a stack shows Start, Stop, Restart and Remove above its rows; a “4 containers, 3 running” count; rich rows on one inset-grouped card, the open one a full-width tint row; a switch (or a spinner while busy, or a chevron when narrow) trails each row, centred vertically; the name, the status line and the image-and-ports line are one line each and truncate at the end, so every row is three lines tall at the 340 pt column maximum.
- **Container inspector**: header (state glyph, name, image and status, stack and health chips); five labelled actions; Logs and Details; Details has Run, Ports, Mounts, Networks and Environment.
- **Images, volumes, networks**: each a list with a one-line explainer and usage; images add a Pull field and a Recipes group; each has an inspector with its properties, who uses it, and its actions.
- **Container form**: a full-window cover; Cancel, the title, Create or Save (semibold); ten groups; a banner above for Docker’s words.
- **Sheets, alerts**: remove container (switches), remove image (Force), new volume, new network, recipe, Docker address; alerts for stack, prune, recipe, volume, network and recreate.
- **Unreachable**: one centred screen replacing the columns; its address field is the way out, so the Docker Address sheet is only for choosing another Docker while connected.

**Never changes:** a 50 pt bar with an inline Headline title (`NAV-07`), plain tint bar items (`NAV-10`), Cancel leading and the confirming action trailing (`NAV-11`), 44 pt rows with 16 pt insets, footers for field errors, destructive items red and last, state as shape plus words.

**Flexes:** column widths (sidebar `min(280, max(200, w × 0.286))`, list `min(340, max(280, w × 0.34))`; `LAYOUT-10`, `LAYOUT-13`); at 700–899 the sidebar hides behind `sidebar.leading` and opens over the list with a dim; below 700 a stack with back buttons, “Back” when the title would not fit (`NAV-09`); the row switch becomes a chevron below 700.

**Selection rule** (`NAV-02`): choosing a place clears the open item; removing the open container, image, volume or network closes its inspector; removing the last container of a stack returns to All (**Measured**).

**Colours** (**Measured**, composited over the real surface):

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on grouped / on row | 18.82 / 21.00 | 17.01 / 13.94 |
| Secondary label on grouped / on row / on code card | 4.85 / 5.16 / 5.16 | 5.95 / 5.27 / 5.27 |
| Secondary label on the search field | 4.60 | 5.26 |
| Tint text on grouped / on row | 4.99 / 5.57 | 6.01 / 4.92 |
| Red text on grouped / on row | 4.83 / 5.38 | 6.03 / 4.94 |
| White on the selected-row tint fill | 5.57 | 5.31 |
| State glyph running (green) on a row | 5.39 | 3.89 |
| State glyph restarting or paused (orange) on a row | 6.01 | 6.78 |
| State glyph stopped on a row | 5.16 | 5.27 |
| Switch on track (system green) against its row / thumb against the on track (MEASURED, known limit) | 2.22 / 2.22 | 6.89 / 2.02 |
| Switch off track against its row (MEASURED, known limit) | 1.27 | 1.52 |
| Selected segment’s thumb against its well (MEASURED, known limit) | 1.33 | 1.91 |
| Tile glyph on each of nine tiles (white or black, whichever is higher) | all ≥ 3 | all ≥ 3 |

| State | Why |
| --- | --- |
| Containers, default | Stack or All; the open row is a tint row |
| Busy | A spinner replaces the switch (or chevron) while Docker works, so a second tap cannot be made |
| Empty | One empty state with the action; the sidebar loses its Stacks group |
| No results | Names the search text so a typo is visible |
| Docker unreachable | Dedicated screen with the reason and an address; not a banner |
| Bad address | One sentence beside the field on the unreachable screen (or in the Docker Address sheet); Connect unavailable |
| Banner | What was being done, then Docker’s words unchanged; selectable, dismissible; at the top so it is seen whatever is open |
| Form, blank image | No red; Create unavailable |
| Form, invalid | One red sentence per group naming its row; Create unavailable |
| Form, Docker refused | A banner above the form; values kept |
| Edit | Footer says what recreating costs; Save asks again |
| Remove container | Sheet with two switches; Remove red |
| Remove stack, prune, recipe, volume, network | Alert: Cancel leading, Remove trailing and red |
| Pull | A meter with a percentage; Pull dimmed |
| Recipe failed | Docker’s words in a banner on the recipe; nothing moved |
| Docker’s own network | No Remove; the footer says why |

## Verify

**Self-test (Measured):** 193 checks pass (8 fewer than before: the switch outline and darker-green checks were removed and replaced by MEASURED lines). Defects found and fixed on the way (the dark-green knob and white-outline fixes below were later removed, see the sizing pass): the sheet title “Choose Another Docker” was cut at 393 points (now “Docker Address”); the dark green knob measured 1.9:1 on its track (the dark green was darkened until the knob held 3.59:1); the switch on a selected tint row had no edge (a white outline was added and is now checked); images sorted dangling ones among named ones; a missing check that a bad address leaves Docker unreachable; the wide list rows wrapped “101 MB · 2 months ago” (usage now has its own line).

**Live input:** not driven. Shortcuts exist in the code (Escape, Return, ⌘N, ⌘S) and were not exercised with real key events. No window was opened.

**Layout (Measured (image)):** window 980×640, iPhone 393×852, landscape 852×393, iPad mini 744×1133, iPad 11″ 834×1194 (sidebar hidden and shown), iPad 13″ 1032×1376, minimum 360×420, light and dark.

## External review

Two rounds. The first build was reviewed by one independent read-only reviewer (Opus), told not to read the shipped app; it re-rendered five images and found them byte-identical to the vault’s. The self-test count and the contrast table it also confirmed. Its findings and what was done:

| Finding | Disposition |
| --- | --- |
| Prune could delete an image a running container uses, once its tag had moved to a rebuilt image | Fixed: containers keep their image by id; tested |
| Edit and Duplicate showed environment values in plain text | Fixed: dots with Show Values; image added |
| Return confirmed Remove Container and Remove Image, and clashed with the Dockerfile field | Fixed: no Return on those; handover updated |
| The recreate “restore on failure” is a simulation Docker cannot do, yet it was labelled Measured | Corrected to Judgement; the safe order (make and start the new one first, rename, then remove the old) is written into the decision |
| Wrong reason (“no container named …”) shown while Docker is down | Fixed and tested across remove, recreate, image and network actions |
| The selection-rule check could not fail | Fixed: it now removes the last container of the stack being viewed |
| Stack dependency order was name order | Fixed: declared dependencies drive order; the failing container is named; tested |
| Banner invented a Docker message (“allocated by …”) | Fixed: an app sentence naming what was being done, then Docker’s words unchanged |
| Paused containers: Start did nothing, switch showed on | Fixed: Start resumes; the switch is off while paused; story 005 and decision 009 say so |
| A hidden Retries value blocked Create | Fixed: checked and kept only for on-failure; tested |
| Edit dropped IPv6-only ports and extra networks | Ports fixed and tested; extra networks stay a loss: open question in the index and a known limit |
| Duplicate shared named volumes and started at once | Fixed: Start Now off and a footer says what is shared; open question about fresh volumes |
| Sheets did not scroll (New Network cut off at 360 by 420) | Fixed in code with a scrolling fit; the render still clips (static), so scrolling is **Not tested** |
| One error turned the whole group red | Fixed: only the field at fault; tested for the helper functions |
| “VARIABLE 1 · Remove” read as the next row’s heading | Fixed: the label and Remove sit above their own fields |
| Segmented control, search field and clear button were 36 pt | Fixed: 44 pt. **Later reversed twice** (the product owner found the controls very large): drawn 36 pt, then the segmented control 32 pt, with the 44 pt hit area kept by extending the hit shape (`A11Y-01` is about the hit area). The clear button stays 44 × 44. The 44 pt hit area is specified in the Swift but **Not tested**: no pointer events were sent |
| Inputs, tabs and action tiles looked very large (product owner), first pass | Search field 44 → 36 pt drawn, segmented control 44 → 36 pt drawn, action tiles 56 → 48 pt. The product owner still found them huge: the pass matched Skills, not Apple. Superseded by the next row |
| Shared component spec pass (switches “ain’t right”, sizes across apps) | **Fixed in the prototype.** Row switches: system green on, plain grey off, no outline, normal thumb shadow, centred vertically in the row (they sat at the top of three-line rows), 16 pt from the edge, unchanged on a selected row (the standard; no recolouring); the selected segment has no outline; chevrons are tertiary; the dot frame is 24 (text at 52 = hairline); rows 10 pt padding and 2 pt line gap; sidebar glyph 17; key column 112; section gaps 24; alert 270 (`MODAL-09`); columns 280 / 300 by the formulas above; the unreachable title is Headline. ActionBar label stays 13 regular. Contrast ratios that fail 3:1 are reported under Known limits, not fixed. **Cost:** the narrower list column wraps status and port lines (see Known limits); the inspector bar is glyph-only at 980. All 74 images re-rendered (the recipe first reproduced all 74 byte-identically); 62 changed, 12 did not show these controls. Viewed before and after: the window light and dark, a form, the minimum size, an iPhone list, iPad 13″ and images. **Not tested:** pointer input |
| Controls still huge after the first pass (product owner), second pass | Fixed in the prototype to Apple’s sizes. Segmented control 36 → 32 pt drawn (28 pt segments in a 2 pt well). The 48 pt tiles, a glyph over a label, became medium bordered buttons 34 pt tall (`CTRL-05`) with a 14 pt glyph and 13 pt label side by side. Where the labels of a row do not fit the column they draw as glyphs only, 44 pt wide, with the name kept for VoiceOver (`ViewThatFits`): the five inspector actions need about 375 pt (glyph-only at 980 wide, where the detail column offers 368, labelled at iPad 13″), the four-action list toolbar needs about 321 pt and is glyph-only in the 300 pt list column, and the one- and two-action bars of images, volumes and networks are labelled. Every button keeps a 44 pt tall hit area added above and below the drawing and taken back out of the layout, so neighbouring hit areas do not overlap (`A11Y-01`, `A11Y-02`). Also: the Docker footer row 56 → 44 pt; the environment, port and mount `Remove` header row 44 → 32 pt with a 28 pt drawn button. **Kept on purpose:** form and list rows at 44 pt with 17 pt text (`LAYOUT-03` requires it, and iPadOS Settings is the same), the 34 pt large title of the sidebar (`TYPE-07`, `NAV-08`), the 50 pt navigation bar, the 36 pt search field (Apple’s height), and the 50 pt `Connect` and empty-state buttons (`CTRL-05`: large is for the single main action of an empty state or sheet). **Judgement:** glyph-only actions are less self-explanatory than labelled ones, which is the price of a compact row; **Not tested:** no pointer events, so the 44 pt hit areas are specified in the Swift, not exercised. Every image was re-rendered from the changed Swift (the recipe first reproduced all 74 committed images byte-identically); 58 of the 74 changed; the 16 that did not show none of these controls. Viewed after the change: the main window, images, volumes and networks lists, the form (new, at 360 wide), the inspector at 360 wide, iPad mini, iPhone list and iPhone details; the rest were rendered and not individually viewed |
| Final consistency pass (content column, tile rings, list rows and toolbar) | **Fixed in the prototype.** List column `min(340, max(280, w × 0.34))` (was 300 / 220 / 0.306); sidebar unchanged. Container rows: status and image-and-ports lines are `lineLimit(1)` with tail truncation, so no row wraps to four lines. The white 1.5 pt ring on `IconTile` is removed with its `selected` parameter (selection is the row highlight only; the tile only appears in detail headers, never on a selected row, so no new low-contrast pair arises). The stack toolbar (Start, Stop, Restart, Remove…) shows its 13 pt labels again: it needs 318 pt at 8 pt padding, more than the 308 pt a 340 pt column offers, so `ActionBar` gained a tightened tier (6 pt padding, 4 pt gaps, 292 pt) that fits from a 324 pt column, that is windows from about 953 pt wide. **Cost:** below that width (a 900 pt window gives a 306 pt column, 274 pt inside the insets) the list toolbar is glyph-only; the inspector bar needs 377 pt tightened, so it is glyph-only until the detail column passes 409 pt (window about 1030 pt), including at 980. All 74 images re-rendered from this Swift (the recipe first reproduced all 74 committed images byte-identically); 36 changed, 38 did not show a three-column window or a tightened bar. Viewed: window light and dark, the minimum size, an iPhone list in dark, iPad 13″ light and the Recreate alert. **Not tested:** pointer input |
| Narrow-row chevrons 1.73:1 light / 2.41:1 dark | Fixed then reversed: secondary label colour, now the standard tertiary (sizing pass) |
| Selected segment against its well 1.33:1 light / 1.91:1 dark | Mitigated with a 1 pt outline, since removed; now a MEASURED known limit (sizing pass) |
| Status text cut off even at 980 wide | Fixed: the status has its own line |
| `building` key missing; connect “returns by itself” untested; down-bad showed an unreachable sheet; duplicate image link; unlabelled “Measured by image”; index contradicted decision 004; Edit name hint and alert wording | Fixed or relabelled in this page and the index |
| Pull meter fill against its track in dark is 1.82:1 | Accepted: the percentage is written beside it; recorded under Known limits |
| Disabled controls are low contrast; light orange against red is 1.12:1 | Accepted: disabled controls are exempt; the restarting and paused states differ by glyph shape |
| The switch is exposed as a button with a value, the alert has no focus trap, the spinner only says “Working” | Open: the port must use the platform controls (see Handoff specs) |
| Agent API: exact name matching, which Docker, structured failure, restart on a stopped container, paused, dependency order source, logs can carry secrets, inconsistent shapes | Fixed in [Agent containers](001-agent-containers.md), with the remote-Docker and secrets-in-logs questions in the index |

A second review of the fixes was not run.

## Handoff specs

- **Layout:** `ui-split-view` with `sidebar`, `content` and `detail` slots (`LAYOUT-13`); one column below 700; the sidebar behind a button at 700–899.
- **Platform controls to use:** `ui-list variant="sidebar"` and `insetGrouped`, `ui-row` with a leading state glyph, `ui-switch` for the row switch, `ui-section` with `footer-tone="error"`, `ui-empty-state`, `ui-banner` with a dismiss, `ui-alert`, a pull-down menu for Network, Restart Policy and Volume in the form (the prototype cycles values instead), `ui-search-field`, a segmented control, a progress meter (`ui-progress`) and a spinner (`ui-activity-indicator`). The form and Docker address use a full-window cover and a form sheet. The live window should use the real `Toggle`, `Picker`, `Menu` and `ProgressView`, with the hand-drawn versions kept only for `--render`, as the text fields already are: the prototype draws them in both modes only to keep the two identical. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `.searchable`, `Toggle`, `.alert`, `.sheet`, `.fullScreenCover`, `ProgressView`.
- **Keyboard and assistive technology (Judgement, untested):** Return confirms a sheet for creating things (volume, network, Docker address) but never a sheet or alert that removes something, and not the recipe sheet (its Dockerfile field takes Return); Escape cancels; ⌘N opens New Container (or New Volume, Network or Recipe in those lists); ⌘S saves the form; arrow keys move through the sidebar and list; focus goes to the first field when a sheet opens and returns to its button on close; each switch is announced as “Stop shop-web-1, on”; a banner and the “Freed 410 MB” toast are announced; each field error is the field’s description; Dynamic Type must be adopted and Text Size scales every size here (`TYPE-02`).
- **Editing fields:** image, names, paths, addresses and Docker values are identifiers: no auto-capitalisation, correction or smart punctuation (`FORM-10`).
- **Narrow rows:** start and stop need a swipe action (Start or Stop, then Restart) at widths below 700; it is specified, not drawn.
- **UIKit mapping:** `NavBar` → `UINavigationBar`; `Section_` and `Row` → inset-grouped cells; `StateDot` → a cell image view; `SwitchView` → `UISwitch`; `ActionBar` → a row of medium `UIButton`s with a bordered or gray configuration, the title dropped when the labels do not fit; `AlertView` → `UIAlertController`; `FilledStyle` → a filled `UIButton.Configuration`; `FormView` → a grouped table in a full-screen modal.

## Known limits and decisions needed

- **Narrow start and stop:** below 700 points there is no row switch; start and stop are in the inspector, and a swipe action is specified but not drawn.
- **Form depth:** the form is one long scroll of ten groups with one field per row. A port takes four rows. It is readable and slow; a denser grid at wide widths, or collapsing rarely used groups (labels, working folder, user, host name), was not tried.
- **Pickers:** Network, Restart Policy and Protocol cycle on tap in the prototype; the real control is a pull-down menu listing the existing networks and volumes. A volume that does not exist yet must still be typeable.
- **Pull is only in the image list**, and neither pull nor build can be cancelled ([Cancel a pull or a build](../stories/023-cancel-a-pull-or-a-build.md)).
- **Logs** are the last 200 lines, refreshed every 2 seconds; a live stream and a longer scrollback are an open question.
- **Edit loses data outside volumes** and the window cannot say how much; the warning says only that something might be lost.
- **Remove sheet closes on a refusal:** Docker’s refusal appears in the top banner after the sheet closes; keeping the sheet open with the banner inside it was not designed.
- **Refresh, 2-second logs, progress and spinner animation, announcements and keyboard reach** are specified and not tested; the renders are static.
- **Long names:** a 60-character container name truncates in the middle in the list and the inspector bar; the full name is in the header.
- **Meter contrast:** the pull meter’s fill against its track is 1.82:1 in dark (the percentage is written beside it).
- **Switch and segmented control contrast (Apple’s own control):** drawn without any outline, darker track or stroke, so the ratios are the platform’s. Switch on track against a white row 2.22:1 light and 6.89:1 dark; white thumb on the on track 2.22:1 and 2.02:1; off track against the row 1.27:1 and 1.52:1; selected segment thumb against its well 1.33:1 and 1.91:1. All below 3:1 except the dark on track (**Measured**, MEASURED lines of the self-test, not asserted). The thumb’s side and the semibold selected label carry the state (**Reviewed**).
- **Truncated port line:** at the 333 pt column of the 980 window, with the 51 pt switch and 16 pt insets, the text is about 177 pt wide, so a long image-and-ports line such as “shop-api:2.3 · 3000→3000/tcp” ends in an ellipsis (“3000→30…”) on a three-line row; the full text is in the VoiceOver label and the Details tab. Status lines fit at this width (**Measured (image)**). The column was not narrowed again.
- **Glyph-only toolbars:** the list toolbar is glyph-only below a 324 pt column (window under about 953 pt), and the inspector bar below a 409 pt detail column (**Measured**: text widths at 13 pt regular).
- **Edit and extra networks:** the form holds one network, so editing a container on several would drop the others.
- **Sheets scroll** when taller than the window, in code; the static renders clip them.
- **Fake Docker:** every Docker behaviour in the prototype is simulated.

## Related

- Story: [Browse containers](../stories/001-browse-containers.md)
- Story: [Find a container](../stories/002-find-a-container.md)
- Story: [Read logs](../stories/003-read-logs.md)
- Story: [Inspect a container](../stories/004-inspect-a-container.md)
- Story: [Start, stop and restart a container](../stories/005-start-stop-restart.md)
- Story: [Manage a stack](../stories/006-manage-a-stack.md)
- Story: [Create a container](../stories/007-create-a-container.md)
- Story: [Edit a container](../stories/008-edit-a-container.md)
- Story: [Duplicate a container](../stories/009-duplicate-a-container.md)
- Story: [Remove a container](../stories/010-remove-a-container.md)
- Story: [Validate the container form](../stories/011-validate-the-container-form.md)
- Story: [Browse and pull images](../stories/012-browse-and-pull-images.md)
- Story: [Remove and prune images](../stories/013-remove-and-prune-images.md)
- Story: [Build images from recipes](../stories/014-build-from-recipes.md)
- Story: [Manage volumes](../stories/015-manage-volumes.md)
- Story: [Manage networks](../stories/016-manage-networks.md)
- Story: [Recover when Docker is unreachable](../stories/017-docker-unreachable.md)
- Story: [Choose another Docker](../stories/018-choose-another-docker.md)
- Story: [See why something failed](../stories/019-see-failures.md)
- Story: [Stay current with Docker](../stories/020-stay-current.md)
- Decision: [Unreachable Docker is a state, not an error](../decisions/002-unreachable-docker-is-a-state.md)
- Decision: [Edit recreates the container, and says what that costs](../decisions/003-edit-recreates-and-warns.md)
- Decision: [Destructive actions ask once](../decisions/004-confirm-destructive-actions-once.md)
- Decision: [Sidebar, list and inspector, collapsing to a stack](../decisions/005-sidebar-list-inspector-that-collapses.md)
- Decision: [Read everything live](../decisions/006-read-everything-live.md)
- Decision: [Removing a recipe keeps its images](../decisions/007-removing-a-recipe-keeps-its-images.md)
- Decision: [Field errors beside the field](../decisions/008-field-errors-beside-the-field.md)
- Decision: [Start and stop from the row](../decisions/009-start-and-stop-from-the-row.md)
- Decision: [Environment values are hidden until shown](../decisions/010-environment-values-hidden-until-shown.md)
