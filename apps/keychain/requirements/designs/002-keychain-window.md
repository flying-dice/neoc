---
type: design
---

# Keychain window

Design handover for the Keychain window. The working prototype is [prototype/Keychain.swift](../prototype/Keychain.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through the swift-prototypes `capture.sh` for the device sizes and the same binary for the wide-window states); none was drawn or captured anywhere else. Every password in the prototype and the images is an obviously fake sample (`fake-…-0002`).

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Keychain --selftest`, 145 checks, all passing) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md), cited by rule ID (`NAV-02`, `MODAL-12`, `A11Y-01`…). Its colours are the tokens in `tokens.css`, written out in the Swift.
2. The vault's stories, decisions and index, grounded in a single brief of the current app that was done at the user's request. The prototype was built from the vault, not from the app's code.
3. Apple's guidance, fetched with Sosumi: [Entering data](https://developer.apple.com/design/human-interface-guidelines/entering-data) (secure fields hide input as filled circles, validate as people type, an action is unavailable until required data is in). The layout follows the sibling [Skills window](../../../skills/requirements/designs/002-skills-window.md) (Judgement: same family of apps, so the same split view).

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering, real keychain prompts. No live window was opened and no key event was sent for this design (other work shared the screen); only `--selftest` and `--render` ran. The prototype is a macOS app: text is the type ramp in the system font (not Inter). In `--render`, text fields, the password field, scroll views and spinners are static stand-ins because `ImageRenderer` cannot draw AppKit controls, so images show layout, not live editing, and a scroll view shows its top only (at 360×420 the lower sections are below the fold). The segmented-style controls, menus, sheets and dialogs are hand-drawn so they render. The keychain is a fake in-memory dictionary. Treat this as a well-checked proposal.

## Discover

**Objective** (from the [index](../index.md)): let a person trust that a password is kept safely, is seen only when they ask, and is removed when they say so.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening Keychain | See what is kept, tell items apart | [Browse items](../stories/001-browse-items.md) |
| Someone with several logins | Look at one account's items | [Browse by account](../stories/002-browse-by-account.md) |
| Someone with many items | Narrow the list | [Find an item](../stories/003-find-an-item.md) |
| Someone who needs a password | See it, only when asked | [Show a password](../stories/004-show-a-password.md) |
| Someone filling in a login elsewhere | Copy it | [Copy a password](../stories/005-copy-a-password.md) |
| Someone saving a password | Add it | [Add an item](../stories/006-add-an-item.md) |
| Someone whose keychain already has one | List it without retyping | [Add an item the keychain has](../stories/007-adopt-an-existing-item.md) |
| Someone who backs out | Not lose typing by accident | [Keep or discard an unsaved item](../stories/008-keep-or-discard-an-unsaved-item.md) |
| Someone retiring a login | Remove it for good | [Delete an item](../stories/009-delete-an-item.md) |
| Anyone hit by a failure | Know why and what to do | [Recover from a failure](../stories/010-recover-from-a-failure.md) |
| Someone answering a prompt | See that the app is waiting | [Know when the keychain is waiting](../stories/013-know-when-the-keychain-is-waiting.md) |

**Context:** a VOS window from 360×420 up, light and dark, pointer, touch and keyboard. The thing on screen is sensitive; screenshots and onlookers are part of the context (Judgement).

## Define

Principles (Judgement):

1. A password is hidden by default, shown on purpose, and forgotten when the person looks away ([decision](../decisions/004-reveal-only-on-request.md)).
2. Find by account, compare in a list, then read: three columns that become a stack ([decision](../decisions/006-three-columns-that-collapse-to-a-stack.md)).
3. Never ask the person to type what the keychain already has: an empty password adopts ([decision](../decisions/007-an-empty-password-adopts.md)).
4. Say what a destructive action does in the person's terms, including what other programs lose ([decision](../decisions/008-delete-removes-the-password-itself.md)).
5. A refusal is one sentence with a next step, beside what it is about; a banner is only for a call that did not get through.
6. Whenever the keychain may wait on a prompt, the screen says so and blocks a second request.
7. Fewer panes at narrower widths, never fewer functions (`LAYOUT-11`).

| Criterion | Tied to | Result |
| --- | --- | --- |
| Browse: sorting, count, digit runs, list holds service and account only | Story 001 | **Measured**, 9 checks |
| Accounts: counts, filter, selection rule, fallback | Story 002 | **Measured**, 6 |
| Search: service, account, case, blank, within an account | Story 003 | **Measured**, 5 |
| Show, hide, forget on leave, back, filter, close; late answers dropped; refusals | Story 004 | **Measured**, 13 |
| Copy: needs Show, confirms, clipboard flag cleared on hide, leave, close | Story 005 | **Measured**, 8 |
| Add: rules, limits after trimming, duplicates, never overwrites, selection, typing clears a refusal | Story 006 | **Measured**, 20 |
| Adopt: empty password, nothing changes, missing item refused | Story 007 | **Measured**, 4 |
| Discard asks only after typing | Story 008 | **Measured**, 5 |
| Delete: removes list and keychain, forgets, cancel | Story 009 | **Measured**, 4 |
| Failure states | Story 010 | **Measured**, 3 |
| Agent list and add: no passwords, sorted, echo, refusals, limits, same sentences | Stories 011, 012 | **Measured**, 4 and 11 |
| Waiting: asking, stale answers, in-flight add and delete, refused delete | Story 013 | **Measured**, 9 |
| Text ≥ 4.5:1 on its real surface; tile glyphs ≥ 3:1; both appearances | `COLOR-14/16`, accessibility NFR | **Measured**, 44 (table below) |
| Row height ≥ 44 (item rows 44 minimum, about 61 with two lines), inset 16, bar 50 with its content centred, section radius 10, hero tile 44 | `LAYOUT-03/04/14`, `LIST-09` | **Measured by image** |
| Every control reachable by keyboard; announcements | Accessibility NFR | **Not tested** |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | A list with inline details (a row expands); Library, items and item | An expanding row hides the password inside the list that must never carry one, and cannot show a delete confirmation well. The sibling Skills window already proves the split view. | Library → items → item |
| What the sidebar holds | Nothing (two columns); accounts with counts | Items have only service and account, so account is the only grouping that needs no new data. It is a proposal with no research, so it is an open question ([decision](../decisions/009-group-by-account-in-the-sidebar.md)). | All Items and Accounts with counts |
| The list row | Service and account text; a tile as well | A tile coloured from the service helps scanning a long list; it is chosen by contrast (**Measured**, 18 checks) and carries no meaning. | Tile, service, account (`LIST-03`) |
| Showing the password | An expanding row; a reveal row in the detail's Password section | A separate Password section with Show and Hide keeps the hidden state, the waiting state and the refusal in one place. | Password section in the detail |
| Hidden state | Fixed dots; dots matching the length | Dots matching the length would leak the length. The prototype uses a fixed run. | Fixed run of dots (**Judgement**) |
| Add form | Full-window cover; form sheet | Three short fields suit a form sheet (`MODAL-18/23`); the previous app opened a full window, a difference the vault does not require. | Form sheet, a top card at compact width |
| Discard | Alert; action sheet | An action sheet for a choice about the person's own action, a popover under Cancel at regular width (`MODAL-12/14`). | Action sheet / popover |
| Delete | Action sheet; alert | A destructive confirmation is an alert (`MODAL-12`). | Alert, Cancel leading, Delete trailing and red |
| Waiting | A global spinner; a spinner where the call started | A spinner in the place of the control that started it says which call is waiting. | Per-control spinner |
| Failure of a call | Toast; banner in the flow | A banner covering content hides controls (**Reviewed**, fixed); in the flow it pushes the content down. | Banner with Retry in the flow |
| Narrow widths | Always three columns; hide the Library; stack | As the Skills window ([decision](../decisions/006-three-columns-that-collapse-to-a-stack.md)). | Three columns ≥ 900, Library behind a button 700–899, stack below 700 |

## The design

<img src="images/keychain-window-light.png" width="720" alt="Keychain at 980 by 640, light: the Library and Accounts sidebar, a list of eight items with key tiles, services and accounts, and github.com open with its Details, a hidden password and a Delete Item row">
<img src="images/keychain-window-dark.png" width="720" alt="The same window, dark">

<img src="images/keychain-window-reveal-light.png" width="520" alt="The password shown in monospace with Hide and Copy Password, light">
<img src="images/keychain-window-revealing-dark.png" width="520" alt="Waiting: the password row says Asking the keychain with a spinner, dark">
<img src="images/keychain-window-library-light.png" width="520" alt="The account alex@example.com chosen: the list shows its three items and the account is highlighted">
<img src="images/keychain-window-newitem-exists-dark.png" width="520" alt="New Item sheet, dark: the keychain already holds a password for vpn.example.com, so the password is red and one sentence under the fields says what to do">

<img src="images/keychain-window-menu-dark.png" width="360" alt="The item's More menu: Copy Account, Delete Item in red, dark">
<img src="images/keychain-window-delete-light.png" width="360" alt="Delete alert: the password of the account is deleted from the keychain of this machine for every program that uses it; Cancel and Delete in red">
<img src="images/keychain-window-discard-light.png" width="360" alt="Discard Changes popover under Cancel in the New Item sheet">
<img src="images/keychain-window-copied-dark.png" width="360" alt="The Copied confirmation at the foot of the detail, dark">

<img src="images/keychain-ipad-11-light.png" width="260" alt="iPad 11 inch portrait, light: the Library is behind a button; the list and the item share the width">
<img src="images/keychain-ipad-11-sidebar-dark.png" width="260" alt="The same size with the Library shown over the list, dark">
<img src="images/keychain-iphone-sidebar-dark.png" width="200" alt="iPhone: the Library as the first screen of a stack">
<img src="images/keychain-iphone-content-light.png" width="200" alt="iPhone: the item list with chevrons and a back button to Keychain">
<img src="images/keychain-iphone-light.png" width="200" alt="iPhone: github.com with Details and the hidden password">
<img src="images/keychain-iphone-reveal-dark.png" width="200" alt="iPhone: the password shown and wrapped, with Hide and Copy Password, dark">

More states, each in light and dark (replace `light` with `dark`): [empty](images/keychain-window-empty-light.png), [no keychain](images/keychain-window-nokeychain-light.png), [loading](images/keychain-iphone-loading-light.png), [no results](images/keychain-window-search-none-light.png), [load failed banner](images/keychain-window-loadfail-light.png), [locked keychain refuses Show](images/keychain-window-revealfail-light.png), [item gone](images/keychain-window-revealgone-light.png), [secret not text](images/keychain-window-revealnottext-light.png), [deleting](images/keychain-window-removing-light.png), [delete refused](images/keychain-window-removefail-light.png), [empty New Item](images/keychain-window-newitem-light.png), [duplicate](images/keychain-window-newitem-dup-light.png), [adding](images/keychain-window-adding-light.png), [compact discard sheet](images/keychain-iphone-discard-light.png), [landscape](images/keychain-iphone-landscape-light.png), [minimum 360×420](images/keychain-min-light.png), [minimum with password shown](images/keychain-min-reveal-light.png).

**Screens.**

- **Library** (`NAV-05`, `TYPE-13`): Large Title "Keychain", a Headline "Library" group with All Items, a Headline "Accounts" group with one row per account in use (glyph, name, count); the chosen one a tint-filled pill.
- **Items** (`LIST-03`, `LAYOUT-03/04`): title is the chosen library; Add (`plus`) trails; search under it; "N items"; rich rows on one inset-grouped card, 44 pt minimum and about 61 pt with the two lines (padding 10, lines 2 apart, top-aligned 29 pt tile, `LIST-09`), service and account; the open item a full-width tint row; an Add Item… row ends the card.
- **Item**: More (`ellipsis.circle`) in the bar; a hero (44 pt tile with radius 10 and a 21 pt glyph, then the service in Title 3 and the account, centred); **Details** (service, account); **Password** (a fixed run of dots and Show; once shown, monospace text with Hide and a Copy Password row); a separate **Delete Item** row in red with a footer that says what it does.
- **New Item sheet**: Cancel, "New Item", Add (semibold, unavailable until service and account are filled); three rows (Service, Account, Password); a footer that reads the adopt note until an error replaces it.
- **Alert, popover, menu**: as in Develop.
- **Waiting and failure**: see the state table.

**Never changes:** a 50 pt bar with an inline Headline title (`NAV-07`), plain tint bar items (`NAV-10`), Cancel leading and the confirming action trailing (`NAV-11`), 44 pt-minimum rows with 16 pt insets, one-sentence errors as footers, destructive items red and last, passwords never in the list.

**Flexes:** column widths: sidebar `min(280, max(200, w × 0.286))` and content `min(340, max(280, w × 0.34))` (about 280 and 333 at 980; the content column follows the same rule at 700–899, where the Library is hidden), the Library overlay 280; at 700–899 the Library hides behind a `sidebar.leading` button and opens over the list with a dim; below 700 the columns become a stack with back buttons named for where they go ("Back" is not used as a label).

**Selection and secrecy rules** (**Measured**): the open item is always in the list (`NAV-02`): choosing an account that excludes it, or a search that hides it, closes it. Going back to the list, choosing another item and closing the window forget a shown password, and take its copy off the clipboard (the flag is tested; the live clipboard was not).

**Colours** (**Measured**, composited over the real surface):

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on grouped | 18.82 | 17.01 |
| Secondary label on grouped / on row | 4.85 / 5.16 | 5.95 / 5.27 |
| Secondary label on the search field | 4.60 | 5.26 |
| Tint text on grouped / on row | 4.99 / 5.57 | 6.01 / 4.92 |
| Red text on grouped / on row | 4.83 / 5.38 | 6.03 / 4.94 |
| White on the selected-row tint fill | 5.57 | 5.31 |
| Tile glyph on each of nine tiles (white or black, whichever is higher) | all ≥ 3 | all ≥ 3 |

Four pairs sit within 0.5 of the 4.5 line (4.60, 4.83, 4.92, 4.94); they pass, and a change to those tokens needs a re-run.

| State | Why |
| --- | --- |
| Loading | A spinner and "Opening the keychain"; nothing else can be done yet |
| No Keychain | An answer, not an error: says why and offers Try Again, because a machine can gain a Secret Service |
| Empty | One empty state in the list with Add Item…; the detail stays blank rather than repeat it |
| No results | Names the search and the account when one is chosen |
| Load failed | A banner in the flow with Retry; the host did not answer, which the person cannot fix |
| Item, hidden | Content first; the password row says it stays in the keychain until asked |
| Item, asking | Spinner and "Asking the keychain…" because the machine may prompt; Show is gone until it answers |
| Item, shown | Monospace, selectable, Hide and Copy Password; the footer says when it is forgotten |
| Show refused | Red footer with a next step: locked, gone, or not text |
| Copied | A short confirmation at the foot of the detail, announced |
| New Item | Add unavailable until service and account are filled; footer explains the empty password |
| Refused add | Footer turns red with the sentence; the password field turns red; the text stays; typing clears it |
| Adding | A spinner in place of Add; the sheet, including Cancel, is unavailable |
| Discard | Action sheet (a popover at regular width): Discard Changes; Keep Editing, Escape or an outside click keeps the sheet |
| Delete | Alert: Cancel leading, Delete trailing and red |
| Deleting / refused | The Delete Item row becomes "Deleting…"; a refusal is one red sentence under the row and the item stays |

## Verify

**Self-test (Measured):** 145 checks pass. Defects found by the design review and fixed: a shown password survived going Back (it would reappear after widening), and a search that hid the open item left it open; a Show answer arriving after Hide would have shown the password; the copy outlived Hide; the agent's "already held" sentence told agents to leave the password empty, which they cannot do; the discard question left the sheet's Return and Escape live; the limit sentences differed between the window and the agent; the banner covered controls.

**Live input:** not driven. Shortcuts exist in the code (Escape, Return, ⌘N) and were not exercised with real key events.

**Layout (Measured by image):** window 980×640, iPhone 393×852, landscape 852×393, iPad mini 744×1133, iPad 11" 834×1194, iPad 13" 1032×1376, minimum 360×420, light and dark; sheets, alerts and menus are rendered from the window that owns their button.

## External review

One read-only reviewer (Opus) was told not to read the shipped app and to read the vault and the prototype, build and run the self-test and look at the images. Its findings and what was done:

| Finding | Disposition |
| --- | --- |
| This design page was missing | Fixed: this page |
| Back, a hiding search, and widening kept a shown password | Fixed in the engine, tested (4 checks) |
| The copy stays on the clipboard after Hide | Fixed: marked concealed and taken off on Hide, leave and close (flag tested; live clipboard **not tested**); expiry time is an open question |
| A late keychain answer would show a password nobody asked for | Fixed: each Show has a token, stale answers are dropped, tested (5 checks); added to stories 004 and 013 |
| The agent "already held" sentence said "leave the password empty"; it also lets an agent probe for credentials | Fixed: agent wording; recorded as [decision 010](../decisions/010-accept-that-an-agent-learns-an-item-exists.md) and an open question; "show it here" became "list it here" |
| Return and Escape stayed live under the discard question; Escape bound twice; no outside click | Fixed: the sheet is disabled while it is open, the dim layer dismisses it |
| Waiting states undefined (Add spinner, Cancel in flight, delete, refused delete) | Fixed: Add becomes a spinner, the sheet and Cancel are unavailable, "Deleting…" row, refusal under it; images added; stories 006, 009, 013 rewritten |
| Search label said "Search skills"; back label "Back"; clear button 36×36 | Fixed: "Search items", labels name the destination, 44×44 hit area |
| Only Copied was announced | Partly fixed: refusals, copy and delete are announced in the prototype (not tested with a screen reader); Show, Hide, Delete and More have no keyboard route yet, specified below |
| Deleting an adopted item can remove the password for another program | Fixed in wording: the alert and the footer say "for every program that uses it"; marking adopted items is an open question |
| Limits undefined (unit, trimming) and sentences differed | Fixed: characters a person sees, counted after trimming; one sentence for window and agent, tested |
| Banner covered the search field and the hero tile | Fixed: in the flow, pushing content down |
| Four contrast pairs close to 4.5 | Accepted: all pass; listed above |
| Self-test gaps (singular, typing clears a refusal, digit sort, circular asking check) | Fixed: each now tests the engine |
| Trash glyph blue beside a red title | Fixed |
| Next steps missing from "locked" and "gone"; No Keychain had no Try Again; No Results ignored the account | Fixed |
| Decisions stated things about people as fact | Fixed: labelled Judgement |
| A shown password wraps at a hyphen, not on any character | Open: SwiftUI breaks at hyphens; a real field needs character wrapping (story 004) |
| Toast covers part of the password at 360×420; `min-revealfail` shows no error above the fold; 201-character render over nine red lines | Accepted: stand-in and scroll artefacts of `ImageRenderer`; the 201-character image was removed and the limit is covered by the self-test |
| Service and account appear three times; empty-state detail column is blank (`FEED-09`); compact sheet is a card not a page sheet (`MODAL-18`); the popover has no arrow (`MODAL-19`) | Accepted for the prototype; port to the platform's sheet and popover |
| Hand-drawn dialogs, menus and sheets instead of platform controls | Accepted for the prototype (`ImageRenderer`); required at the port |
| Final consistency pass: content column too narrow for dense lists; white ring on the selected-row tile | Fixed: content `min(340, max(280, w × 0.34))` (about 333 at 980), ring removed; rows still truncate on one line at 280, so no row change; the self-test passes (145 checks) and every image was re-rendered from the committed Swift |
| Without the ring the tile meets the selected-row fill at low contrast (tile 0 is the tint blue itself) | Known limit: **Measured** by `--selftest` as `MEASURED` lines (light 1.01 to 2.63, dark 1.05 to 3.53), not asserted; the glyph on the tile still passes 3:1 and the row fill marks the selection |
| The Add Item… row is still cut at the fold of the static 980 × 640 render | Known limit: the wider column does not change row height (about 61 pt, fixed by the spec), so about half the row shows; the live window scrolls, and the 834 × 1194 iPad image shows it whole |
| Sizes differed from the shared component spec (56 pt item rows, 64 pt hero tile, 280 alert, 320 content column, bar content 3 pt high, 96 key column, 36 pt spinner) | Fixed: see Consistency pass; the self-test still passes (145 checks) and every image was re-rendered |

## Consistency pass: shared component sizes

Keychain was sized to the cross-app component spec (the same sizes in every app of the family). What changed, with the rule each follows:

| Part | Now | Rule |
|---|---|---|
| Bar content | the 44 pt items and the title are centred in the 50 pt bar (they sat 3 pt high) | `NAV-10`, Layout metrics |
| Item row | 44 minimum, padding 10, lines 2 apart, top-aligned 29 pt tile, about 61 pt for two lines (was 56 with padding 8) | `LIST-09`, `LAYOUT-03` |
| Shared row (Add Item…, Delete Item, Copy Password) | padding 10, lines 2 apart | `LAYOUT-03/04` |
| Sidebar glyph | 17 pt in a 24 pt frame | `LIST-05`, `NAV-05` |
| Search field | drawn 36, hit area 44 (`contentShape` inset by -4), clear button 44 × 44 | `A11Y-01` |
| Hero tile | 44 pt, radius 10, glyph 21 (was the 29 pt tile scaled 2.2 times to 64) | `LAYOUT-14` |
| Details and Password key column | 112 (was 96); the New Item labels stay 96 | `FORM-05` |
| Alert | 270 wide (was 280) | `MODAL-09` to `MODAL-13` |
| Content column | `min(340, max(280, w × 0.34))`, about 333 at 980 (final pass; the 300 of the first pass was `min(300, max(220, w × 0.306))`, before that `min(320, max(240, w × 0.33))` and a fixed 300 at 700–899) | `LAYOUT-10`, `LAYOUT-13` |
| Selected-row icon tile | no white ring: selection is the row's tint fill only (was a 1.5 pt white outline) | `LIST-09`, `COLOR-16` |
| Pane spinner | 28 (was 36) | `FEED-06` |

This app draws no segmented control, switch, action bar, prominent-button row or chip, so the sizes for those do not apply, and it had no contrast-driven stroke or darker fill on a standard control to remove (the final pass then removed the white ring on the selected-row tile). Not changed because they already followed the spec: the sheet (540 wide, 50 bar), the toast, the banner, the menu (250 wide) and the action sheet. The hero stays centred (the spec centres a Title 3 title here) rather than becoming a leading header. Side effect: with the taller rows the Add Item… row is cut by the fold of the static 980 × 640 render (a live window scrolls; the wider column of the final pass did not bring it back). No action turns glyph-only at any width, because there is no labelled action row.

## Handoff specs

- **Layout:** `ui-split-view` with `sidebar`, `content` and `detail` slots (`LAYOUT-13`); one column below 700; the Library behind a button at 700–899.
- **Platform controls to use:** `ui-list variant="sidebar"` and `insetGrouped`, `ui-row` with `icon` and `icon-color` for tiles, `ui-section` with `footer-tone="error"`, `ui-empty-state`, `ui-banner`, `ui-alert`, `ui-action-sheet`, a pull-down menu, `ui-search-field`, and a form sheet for New Item with a secure text field for the password. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `.searchable`, `.alert`, `.confirmationDialog`, `.sheet`, `SecureField`.
- **Secrecy:** a copy must be written as concealed and local-only and removed on Hide, leave and close if still present; a Show answer must carry a token and be dropped when stale; the password must never enter the list's model, a log, an accessibility label while hidden, or a state-restoration snapshot (**Judgement**, untested).
- **Keyboard and assistive technology (Judgement, untested):** Return adds in the sheet; Escape cancels and means Keep Editing in the discard popover; ⌘N adds an item; ⌘F focuses search; arrow keys move through the Library and list; Return on Show or Hide toggles it; ⇧⌘C copies the shown password; ⌘⌫ asks to delete; focus goes to Service when the sheet opens and returns to Add when it closes, and after a delete moves to a neighbouring item or Add Item; Copied, errors, "Asking the keychain", and the result of delete are announced; the hidden password reads "Hidden"; each error is its field's description; Dynamic Type must be adopted (`TYPE-02`).
- **Editing fields:** service and account are identifiers, so no auto-capitalisation or correction (`FORM-10`); the password field has no suggestions.
- **UIKit mapping:** `NavBar` → `UINavigationBar`; the Library → a collection list in the sidebar appearance; `Section_` and `Row` → inset-grouped cells; `IconTile` → the row's icon tile; `ActionSheet` and `AlertView` → `UIAlertController`; `Banner` → a banner view in the content column.

## Known limits and decisions needed

- **Grouping by account:** a designer's proposal with no research; the product owner decides whether the sidebar earns its column.
- **Copy and the clipboard:** whether Copy Password exists at all, and if so how long a copy may stay on the clipboard.
- **Auto-hide:** a shown password hides on Hide, leaving and closing, not on a timer or when the window loses focus.
- **Several revealed at once:** one item is open at a time, so one password can be shown at a time.
- **Identity:** `GitHub.com` and `github.com` are different items today; only surrounding whitespace is ignored.
- **Agent probing:** an agent's refused add confirms that a credential exists ([decision 010](../decisions/010-accept-that-an-agent-learns-an-item-exists.md)).
- **Long names:** a 200-character service truncates in the middle in the list and the title; the full text is in Details. Not rendered (the earlier render was a stand-in artefact).
- **Adopted items** look like any other; deleting one affects other programs.
- **Open accessibility and keyboard work:** specified above; none tested live. The four near-threshold contrast pairs are 4.60, 4.83, 4.92 and 4.94.
- **Standard controls:** no control here is an Apple control drawn with extra strokes or fills for contrast, so no contrast ratio is left as a known limit of one; every text and tile pair above passes.
- **Renders:** with the 61 pt item rows the Add Item… row is below the fold of the 980 × 640 render; scroll views show their top only, so at 360×420 the Password section is partly below the fold in `min-reveal`.

## Related

- Story: [Browse items](../stories/001-browse-items.md)
- Story: [Browse by account](../stories/002-browse-by-account.md)
- Story: [Find an item](../stories/003-find-an-item.md)
- Story: [Show a password](../stories/004-show-a-password.md)
- Story: [Copy a password](../stories/005-copy-a-password.md)
- Story: [Add an item](../stories/006-add-an-item.md)
- Story: [Add an item the keychain has](../stories/007-adopt-an-existing-item.md)
- Story: [Keep or discard an unsaved item](../stories/008-keep-or-discard-an-unsaved-item.md)
- Story: [Delete an item](../stories/009-delete-an-item.md)
- Story: [Recover from a failure](../stories/010-recover-from-a-failure.md)
- Story: [Know when the keychain is waiting](../stories/013-know-when-the-keychain-is-waiting.md)
- Decision: [Never overwrite a password](../decisions/002-never-overwrite-a-password.md)
- Decision: [The list holds service and account only](../decisions/003-the-list-holds-service-and-account-only.md)
- Decision: [Reveal only on request](../decisions/004-reveal-only-on-request.md)
- Decision: [No editing: delete and add again](../decisions/005-no-editing-delete-and-add-again.md)
- Decision: [Library, items and item: three columns that collapse to a stack](../decisions/006-three-columns-that-collapse-to-a-stack.md)
- Decision: [An empty password adopts an existing item](../decisions/007-an-empty-password-adopts.md)
- Decision: [Delete removes the password itself](../decisions/008-delete-removes-the-password-itself.md)
- Decision: [Group by account in the sidebar](../decisions/009-group-by-account-in-the-sidebar.md)
- Decision: [Accept that an agent learns an item exists](../decisions/010-accept-that-an-agent-learns-an-item-exists.md)
