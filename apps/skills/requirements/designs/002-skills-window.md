---
type: design
---

# Skills window

Design handover for the Skills window. The working prototype is [prototype/Skills.swift](../prototype/Skills.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Skills --selftest`, 148 checks, all passing, plus four MEASURED known-limit lines) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; rule IDs are cited as `NAV-05`, `LIST-03`…. Its colours are the tokens in `tokens.css`, written out in the Swift.
2. A reference design the owner supplied (two screenshots of a skill-registry prototype: Library and Tags, a rich skill list, a detail with Preview and Source and a Properties card). Its structure and several details were adopted (see Develop). Its Published and Drafts, modified times and Download were **not** adopted, because they are new product concepts; they are open questions in the index.
3. Apple's guidance, fetched with Sosumi: [Split views](https://developer.apple.com/design/human-interface-guidelines/split-views), [Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars), [Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets), [Action sheets](https://developer.apple.com/design/human-interface-guidelines/action-sheets), [Segmented controls](https://developer.apple.com/design/human-interface-guidelines/segmented-controls), [Text views](https://developer.apple.com/design/human-interface-guidelines/text-views).

Where the repo departs from Apple on purpose (pre-Liquid Glass look, accessible red and blue), the repo wins.

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering. The prototype is a macOS app: text is set at the ramp's point sizes in the system font (the vos font, Inter, is not used). In `--render`, text fields, the text editor and scroll views are static stand-ins because `ImageRenderer` cannot draw AppKit controls, so images show layout, not live editing; the segmented control, menus, sheets and dialogs are hand-drawn so they render. Live pointer and keyboard input was not driven. Treat this as a well-checked proposal.

The design was made from the vault, the styleguide and the owner's reference, not from the shipped app.

## Discover

**Objective** (from the [index](../index.md)): let a person trust what an agent will be told, and change it safely.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening Skills | See what exists, with enough detail to tell skills apart | [Browse skills](../stories/001-browse-skills.md) |
| Someone looking for a group | Choose a tag | [Browse by tag](../stories/012-browse-by-tag.md) |
| Someone with many skills | Narrow the list | [Find a skill](../stories/003-find-a-skill.md) |
| Someone checking a skill | Read it rendered or as source | [Read a skill and its files](../stories/002-read-a-skill.md) |
| Someone reusing text | Copy it | [Copy a skill's text](../stories/013-copy-skill-text.md) |
| An author | Add skills and files | [Add a skill or a file](../stories/004-add-a-skill.md) |
| An author | Write a file with a preview | [Edit a file in the editor](../stories/011-edit-a-file.md) |
| An author | Rename and tidy | [Rename a skill or a file, and remove a file](../stories/005-edit-a-skill.md) |
| An author who backs out | Not lose work by accident | [Keep or discard unsaved changes](../stories/006-keep-or-discard-changes.md) |
| An owner pruning skills | Remove one safely | [Delete a skill](../stories/007-delete-a-skill.md) |
| Anyone hit by a failure | See why and retry | [Recover from a failure](../stories/008-recover-from-a-failure.md) |

**Context:** a VOS window from 360×420 up, light and dark, pointer, touch and keyboard.

## Define

Principles (Judgement):

1. Browse by group, compare in a list rich enough to choose from, then read ([decision](../decisions/005-three-columns-that-collapse-to-a-stack.md)).
2. Reading is the default and shows the skill as an agent will receive it, rendered or as source ([decision](../decisions/004-separate-reading-from-editing.md)).
3. Writing gets a full-window editor, and saving is per file ([decision](../decisions/006-save-each-file-on-its-own.md)).
4. Say what an edit or delete will and will not do to agents that already have the skill ([decision](../decisions/002-agents-keep-the-copy-they-were-given.md)).
5. An error is one sentence under the field it is about, with an example.
6. Fewer panes at narrower widths, never fewer functions (`LAYOUT-11`).

| Criterion | Tied to | Result |
| --- | --- | --- |
| Browse: sorting, front matter, file counts | Story 001 | **Measured**, 10 checks |
| Read: properties, source, Markdown blocks, file order, selection | Story 002 | **Measured**, 10 |
| Search by name or description, case-insensitive | Story 003 | **Measured**, 4 |
| Add: name, path, description rules; template; escaping; selection; filters cleared | Story 004 | **Measured**, 16 |
| Editor and renames (dirty, save, limit, blank SKILL.md, only that file changes) | Stories 011, 005 | **Measured**, 11 |
| Discard asks only when changed | Story 006 | **Measured**, 4 |
| Delete skill and file; SKILL.md is never deleted | Story 007 | **Measured**, 3 |
| Removed skill and removed file have their own messages | Story 008 | **Measured**, 2 |
| Tags (flow, block, quoted, case), counts, library filtering, fallbacks | Story 012 | **Measured**, 13 |
| Copy confirms; tile index stable | Story 013 | **Measured**, 2 |
| Text ≥ 4.5:1 on its real surface; tile glyphs ≥ 3:1; both appearances | `COLOR-14/16`, accessibility NFR | **Measured**, 44 (tables below) |
| Row height ≥ 44, inset 16, bar 50 with its content centred, section radius 10, segmented control drawn 32, alert 270 wide, sheet sections 24 apart | `LAYOUT-03/04/14`, `NAV-10`, `CTRL-05`, `MODAL-09`, the shared component spec | **Measured by image** |
| Every control reachable by keyboard; announcements | Accessibility NFR | **Not tested** |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | A list and a form; sidebar, files and detail; Library, skills and skill | The first two were built. The owner's reference shows Library and tags, then a skill list, then the skill, with files inside it. That keeps the list and the skill side by side. | Library → skills → skill |
| What the sidebar holds | Skills; Library and tags | With a list column for skills, the sidebar is free for groups. Tags come from front matter ([decision](../decisions/008-tags-and-version-come-from-front-matter.md)), so no new storage. | Library (All Skills) and Tags with counts |
| The list row | Name and a line; the reference's rich row | A tile, name, version, tags and files, and two lines of description tell skills apart without opening them. | Rich row (`LIST-03`) |
| Reading a skill | Raw text; rendered; both | The reference's Preview and Source switch serves both needs. Properties above the text show the front matter as a card with tag chips. | Preview and Source |
| Where Markdown is written | Fields; a sheet; a full-window editor | Apple: prolonged editing suits a full-screen presentation, short tasks a form sheet (`MODAL-18/23`). | Full-window editor; form sheets for names and paths |
| Discard and delete | One dialog; alert for delete, action sheet for discard | Apple: an action sheet for choices about an action the person started, an alert for a destructive confirmation (`MODAL-12/14`). | Alert; action sheet (a popover at regular width) |
| Narrow widths | Three columns always; hide the Library; stack | At 834 the columns truncated names in an earlier render. | Three columns at ≥900, Library behind a button 700–899, stack below 700 |
| Tile colours | A fixed hash palette; the `--ios-*` tokens with the better glyph | Five of the system colours fail 3:1 for a white glyph; choosing black or white per tile passes in every case (**Measured**, 18 checks). | Tokens, glyph chosen by contrast; blue is left out because it is the selection colour |
| Copy | A bar button always; a button when wide, a menu item when narrow | At 393 a third bar item squeezed the back button (**Reviewed**). | Button when wide, menu when narrow |

## The design

<img src="images/skills-window-light.png" width="720" alt="Skills at 980 by 640, light: the Library and Tags sidebar, the list of seven skills with tiles, versions, tags and descriptions, and code-review open with its Properties card and rendered text">
<img src="images/skills-window-dark.png" width="720" alt="The same window, dark">

<img src="images/skills-window-detail-source-dark.png" width="520" alt="The Source tab, dark: the Files card first, then SKILL.md with line numbers directly on the ground">
<img src="images/skills-window-list-tag-light.png" width="520" alt="The review tag chosen: the list shows the two skills that carry it and the tag is highlighted">
<img src="images/skills-window-editor-preview-dark.png" width="520" alt="The editor on Preview, dark">

<img src="images/skills-window-detail-menu-light.png" width="360" alt="The skill's More menu, anchored under its button: Copy, Add File, Rename Skill, Delete Skill in red">
<img src="images/skills-window-editor-discard-dark.png" width="360" alt="Discard Changes popover anchored under Cancel in the editor, dark">
<img src="images/skills-window-newskill-error-light.png" width="360" alt="New Skill sheet with a name that has a space: the name is red and one sentence under it gives the rule and an example">
<img src="images/skills-window-copied-dark.png" width="360" alt="The Copied confirmation at the foot of the detail, dark">

<img src="images/skills-ipad-11-light.png" width="260" alt="iPad 11 inch portrait, light: the Library is hidden behind a button; the list and the skill share the width">
<img src="images/skills-ipad-11-sidebar-dark.png" width="260" alt="The same size with the Library shown over the list, dark">
<img src="images/skills-iphone-library-dark.png" width="200" alt="iPhone: the Library as the first screen of a stack">
<img src="images/skills-iphone-list-light.png" width="200" alt="iPhone: the skill list with chevrons and a back button to Skills">
<img src="images/skills-iphone-light.png" width="200" alt="iPhone: code-review with Properties and the rendered text">
<img src="images/skills-iphone-nofm-dark.png" width="200" alt="iPhone: a skill with no front matter, dark: Properties explains where a description goes">

More states, each in light and dark (replace `light` with `dark`): [empty](images/skills-window-empty-light.png), [no results](images/skills-window-search-none-light.png), [load failed](images/skills-iphone-loadfail-light.png), [a file pushed inside a skill](images/skills-window-file-light.png), [editor with a refused save](images/skills-iphone-editor-refused-light.png), [new file error](images/skills-min-newfile-error-light.png), [delete skill](images/skills-window-delete-skill-light.png), [landscape](images/skills-iphone-landscape-light.png), [minimum 360×420](images/skills-min-light.png), [minimum editor](images/skills-min-editor-light.png), [compact discard sheet](images/skills-iphone-editor-discard-light.png).

**Long content** (decision 009; each also in dark, replace `light` with `dark`). One skill with a 64-character name, a description that is one long URL, a tag too long for any chip, a long file path, a very long unbroken word, a long URL in the text, a wide code line and a wide table. Nothing is wider than the screen: prose wraps inside the word, the name is cut in the bar and wraps in Properties, the tag chip and the file name are cut with an ellipsis, and the code block and table are clipped at their box with a scroll indicator. The render shows the boxes as static, clipped stand-ins because `ImageRenderer` cannot draw a scroll view; the live prototype scrolls them.

<img src="images/skills-iphone-longcontent-light.png" width="200" alt="iPhone, light: the long-content skill. The name wraps in Properties and is cut in the bar, the long URL description wraps, the tag chip ends in an ellipsis, the file name is cut in the middle, and the unbroken word wraps inside itself">
<img src="images/skills-iphone-longcontent-source-light.png" width="200" alt="iPhone, light, Source tab: the Files card first, then the numbered source on the white ground; every long line wraps and keeps its number">
<img src="images/skills-iphone-longcontent-list-light.png" width="200" alt="iPhone, light: the list with the 64-character name cut with an ellipsis in its row">
<img src="images/skills-min-longcontent-light.png" width="200" alt="Minimum 360 by 420, light: the same skill; nothing runs past the right edge">
<img src="images/skills-min-longcontent-source-light.png" width="200" alt="Minimum 360 by 420, light, Source tab">
<img src="images/skills-window-longcontent-light.png" width="520" alt="The wide window with the long-content skill open">
<img src="images/skills-iphone-longcontent-code-light.png" width="200" alt="iPhone, light, Preview of wide.md: the code line runs past the right edge of its box and is clipped there, with a scroll indicator under it; the table is clipped the same way; the prose around them wraps">
<img src="images/skills-min-longcontent-code-light.png" width="200" alt="Minimum 360 by 420, light: the same file; the code line and the table are clipped at their boxes">

**Screens.**

- **Library** (`NAV-05`, `TYPE-13`): Large Title, a Headline "Library" group with All Skills, a Headline "Tags" group with one row per tag in use; each row a glyph, name and count, the chosen one a tint-filled pill.
- **Skill list** (`LIST-03`, `LAYOUT-03/04`): title is the chosen library; Add (`plus`) trails; search under it (`NAV-14`); a "7 skills" count; rich rows on one inset-grouped card, the open skill a full-width tint row.
- **Skill** (detail): Copy, Edit and More in the bar; a Preview and Source switch; **Properties** (name, description in full, version, tags as chips, anything else); **Files** (other files with line counts, a chevron each, Add File…); then the rendered SKILL.md. Properties and Files are secondary-grey cards on the **white** ground, and the text of the skill is on that ground below them (decision 010). Choosing a file pushes it inside the detail with a back button named for the skill. On Source the Files card comes first, then the numbered text with no card of its own, so the cards never move between tabs.
- **Editor**: a full-window cover; Cancel, the path, Save (semibold); Write and Preview for Markdown; a monospace text area; a footer with counts that turns into the reason Save is unavailable.
- **Sheets, alert, action sheet, menus**: as in Develop.

**Sizes** (the shared component spec, **Measured by image**): the bar is 50 pt with the title and the 44 pt items centred in it; rows are 44 minimum with 10 pt vertical padding and 2 pt between the title and subtitle lines; sidebar and row glyphs are 17 pt in a 24 pt frame; the search field is drawn 36 with a 44 pt hit area and a 44×44 clear button; the segmented control is drawn 32 (segments 28 plus the 2 pt well) with a 44 pt hit area added vertically only (`A11Y-01/02`), labels 13 medium, selected 13 semibold, and the raised thumb carries only its normal shadow, no outline; Markdown H1 is 22 bold (`TYPE-21`); sheets are `min(540, width - 32)` wide with sections 24 apart; the alert is 270 wide with 44 pt buttons; the action-sheet popover is 280 and the pull-down 250; the sidebar is `min(280, max(200, w × 0.286))` and the list (the content column) `min(340, max(280, w × 0.34))`, the same formula at 700–899 where the sidebar is hidden; the overlay sidebar is 280. A selected row's tile carries no ring: selection is the row highlight only. Skills has no action bar, switch or prominent button inside a row, so those parts of the spec do not apply. At the 360 minimum and on a phone every bar fits with its labels; no action had to become glyph-only.

**Never changes:** a 50 pt bar with an inline Headline title (`NAV-07`), plain tint bar items (`NAV-10`), Cancel leading and the confirming action trailing (`NAV-11`), 44 pt rows with 16 pt insets, one-sentence errors as footers, destructive items red and last.

**Flexes:** column widths (280/333 at 980, shrinking toward the kit minimums; the list never narrower than 280); at 700–899 the Library hides behind a `sidebar.leading` button and opens over the list with a dim; below 700 the columns become a stack with back buttons, falling back to "Back" when the title would not fit (`NAV-09`).

**Selection rule** (`NAV-02`): the open skill is always in the list. Choosing a tag that excludes it closes it; adding a skill clears any search and tag that would hide it; a tag nobody carries any more returns to All Skills (**Measured**).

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

| State | Why |
| --- | --- |
| Library | Default; All Skills chosen; tags with counts |
| Empty | One empty state in the list; the Library lists zero skills and the detail stays blank rather than repeat it |
| No results | Names the search text so a typo is visible |
| Load failed | A reason and Try Again, because a host that did not answer is not something the person can fix |
| Skill, Preview / Source | Content first; Edit one tap away |
| No front matter | Properties says where a description goes instead of showing an empty card |
| Editor | Save unavailable until the text differs, and for a blank SKILL.md or an over-limit file; the footer says why |
| Save refused | A banner above the text; the text stays; it clears when typing resumes |
| Discard | Action sheet (a popover at regular width): Discard Changes; Cancel, Escape or an outside click means keep editing |
| Delete | Alert: Cancel leading, Delete trailing and red |
| Copied | A short confirmation at the foot of the detail |

## Verify

**Self-test (Measured):** 148 checks pass. Defects found and fixed on the way: a quoted description with `#` and an escaped quote parsed wrongly; 75% white on the selected row missed 4.5:1; the search placeholder was 4.36:1; saving into a removed skill recreated it; a tag could be left open with nothing highlighted.

**Live input:** not driven. Shortcuts exist in the code (Escape, Return, ⌘N, ⌘E, ⌘S) and were not exercised with real key events.

**Layout (Measured by image):** window 980×640, iPhone 393×852, landscape 852×393, iPad 11" 834×1194, minimum 360×420, light and dark; menus, sheets and dialogs are rendered from the column that owns their button.

## External review

Three read-only reviewers (Opus) were told not to read the shipped app. The first two covered the earlier designs; their fixes are carried above (anchored menus, `16 pt` alignment, escaped descriptions, per-file save, discard popover, and so on). The third reviewed this structure against the stories and the styleguide and confirmed every image current (7 of 7 re-rendered byte-identical). Its findings:

| Finding | Disposition |
| --- | --- |
| A tag hid the open skill; adding a skill inside a tag hid it; a vanished tag left nothing highlighted | Fixed, tested (story 012, 004) |
| The row said "2 files" while Files listed one (it counted SKILL.md) | Fixed: counts other files, "No files" when none |
| Tags broke on block lists, quoted items and capitals | Fixed, tested; accepted forms are written in story 012 |
| The no-front-matter state had a fake "none" row and no image | Fixed: header and explanation only; image added |
| Selected segment in dark looked pressed in; label said "Write or preview" on Preview/Source; 28 pt high; capped at 260 in the editor | Fixed: raised thumb, per-use label, 36 pt, full width |
| Source: `fill4` card, gutter cut at four digits, 13 pt against 15 pt in the editor | Fixed: grouped-row card, gutter sized to the digits, 15 pt |
| Markdown `#` was a Large Title inside a pushed view | Fixed: Title 2 and below |
| Properties keys lowercase and cramped; mono values beside Body | Fixed: title-case, 112 pt column, Body values |
| Version as 13 pt mono | Fixed: Footnote, tabular; "v" prefix in both list and card |
| Tile glyph colour flipped for blue; blue tile equal to the selection fill; 7 pt radius | Fixed: blue left out, radius 6; glyph colour chosen by contrast stays (**accepted**: tokens only, see Develop) |
| Copy, Edit and More squeezed the back button to "Back" at 393 | Fixed: Copy moves into More when narrow |
| Toast centred on the window, capsule shaped, not announced | Fixed: centred on the detail, radius 14, announced |
| Sidebar title, headers and rows on three different lines; section gap 16 | Fixed: aligned at 24, gap 22 |
| Files buried below a long SKILL.md | Fixed: Files follow Properties |
| Clear-search button 36×36 (`A11Y-01`) | Fixed: 44×44 frame; the field's hit area is 44 tall (`.contentShape` inset -4) |
| List loses its scroll position on Back in the stack (story 002's "never loses the place") | Open: needs persistent columns |
| Arrow-key navigation in the Library and list; announcements for save and delete; field errors tied to fields (`FORM-21`); focus on open and return on close; cancelling a sheet with typed input does not ask (`MODAL-17`); banner has no Retry | Open: specified under Handoff specs |
| Hand-drawn dialogs, segmented control and menus instead of platform controls | Accepted for the prototype (`ImageRenderer`); required at the port |
| Consistency pass against the shared component spec (cross-app audit): segmented control 40 pt drawn, bar content 3 pt high, rows 8 pt padding with a 1 pt line gap, 36 pt clear button, unsized sidebar glyphs, Markdown H1 semibold, sheet sections 28 apart, alert 280 wide | Fixed: sizes in the Sizes paragraph above, all 140 images re-rendered from the changed Swift. The wide search-none images had carried a stray `nofm:select:triage` in the search text from an old capture run; they now show `zzz`. The segment-thumb contrast the 32 pt standard look leaves is a known limit |
| Final consistency pass: content column `min(340, max(280, w × 0.34))` in place of 300 (also at 700–899); no white ring or outline on a selected row's tile | Fixed: the list widens to 333 at 980 and no row had to change; the ring and the `selected` parameter are removed from `IconTile`. The tile against the selected fill is a known limit (Known limits). All 144 images re-rendered from the committed Swift after reproducing three committed images byte-identically; the wide no-results images carry only `zzz` in the search |
| The skill pane was on the grouped grey, and Source put the whole body in a grey card (the reader's view on a phone: the body should not be on grey) | Fixed: the pane is on the primary ground, Properties and Files are secondary-grey cards, Source has no card (decision 010). The tile ring, the segmented thumb and chips are unchanged. 56 existing images changed (dark is the same colour on both grounds) |
| Source put the Files card after the text; Preview had it before the body | Fixed: Files comes first in both tabs, so the cards never move and the body is always last (decision 010) |
| **Gap in the design:** nothing said what happens to content wider than the screen. The first phone build let one long unbroken word or URL make the detail about 1,980 pt wide on a 393 pt screen, so the page could be panned and scaled sideways | Fixed in the design: a no-sideways-overflow requirement on the index, acceptance criteria on stories 001, 002, 003, 004 and 011, decision 009, a `longcontent` state with a 64-character name, a long tag, path, word and URL, a wide code line and a wide table, handled by wrapping, ellipsis and a scroll box, and 12 new images. Preview scrolls code blocks and tables in their box and Source wraps every line (decision 009 says so for both; the prototype before this pass wrapped the code line in Preview, which contradicted the decision and is fixed, shown in the `wide.md` images). Self-test: 15 new checks on the engine rules (which blocks wrap and which scroll inside, chip rows never wider than their container at five widths). The wrapping inside a box is the platform's and is checked by image, not measured (Known limits) |

## Handoff specs

- **Layout:** `ui-split-view` with `sidebar`, `content` and `detail` slots (`LAYOUT-13`); one column below 700; the Library behind a button at 700–899 (HIG split views at intermediate widths).
- **Platform controls to use:** `ui-list variant="sidebar"` and `insetGrouped`, `ui-row` with `icon` and `icon-color` for tiles, `ui-section` with `footer-tone="error"`, `ui-empty-state`, `ui-banner`, `ui-alert`, `ui-action-sheet`, a pull-down menu, `ui-search-field`, a segmented control, and a form sheet for names and paths. The editor is a full-window cover. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `.searchable`, `.alert`, `.confirmationDialog`, `.fullScreenCover`.
- **Keyboard and assistive technology (Judgement, untested):** Return adds or saves in a sheet; Escape cancels and means Keep Editing in the discard popover; ⌘S saves; ⌘N adds a skill; ⌘E edits; arrow keys move through the Library, list and file rows; focus goes to the first field when a sheet opens and returns to its button when it closes; save, delete, copy and errors are announced; each error is the field's description; Dynamic Type must be adopted and Text Size scales every size here (`TYPE-02`). In Source, the line numbers are hidden from VoiceOver, and a drag selection currently runs across numbers and text, which needs separating at the port (`TYPE-48`).
- **Long content (decision 009):** nothing is allowed to size its parent past the screen. In a web port: `min-width: 0` on every flex or grid child that holds text, `overflow-wrap: anywhere` on prose, source and Properties values, one-line `text-overflow: ellipsis` on names, chips and titles (middle cut for file names needs a split span), `overflow-x: auto` on code and table boxes with their own scroll indicator, and no `overflow-x: hidden` on the page used to hide a wide child (that hides the symptom; headless browsers will not show it). Keep pinch zoom enabled.
- **Editing fields:** names and paths are identifiers, so no auto-capitalisation or correction (`FORM-10`); the editor offers no smart punctuation.
- **UIKit mapping:** `NavBar` → `UINavigationBar`; the Library → a collection list in the sidebar appearance; `Section_` and `Row` → inset-grouped cells; `IconTile` → the row's icon tile; `ActionSheet` and `AlertView` → `UIAlertController`; `FilledStyle` → a filled `UIButton.Configuration`.

## Known limits and decisions needed

- **Standard control contrast (Measured):** the segmented control uses Apple's look with no outline on the raised segment, so on the white skill pane the thumb against its well is 1.21:1 in light and 1.91:1 in dark. `COLOR-16` asks 3:1 for a part that shows a control's state; Apple's own control does not meet it either, and the selected label is also semibold. The self-test prints these as `MEASURED` lines, neither asserted nor failed.
- **Selected-row tile contrast (Measured):** with the white ring removed, a tile is no longer separated from the selected row's tint fill by an outline. Measured per tile against that fill, the lowest is 1.01:1 in light and 1.05:1 in dark (tile 0), the highest 2.63 and 3.53. `COLOR-16` asks 3:1 for a graphic that carries meaning; the tile is decoration beside the name and selection is carried by the row highlight, so this is recorded, not fixed. The self-test prints it as a `MEASURED` line.
- **Status and age:** the reference shows Published and Drafts and "updated 3d ago". Skills has neither; adding them is a product decision.
- **Download:** the reference has a download button; export is out of scope today.
- **Writing aids:** no Markdown formatting bar and no check of malformed front matter.
- **Long names:** a 64-character skill name truncates in the list and the Library title; the full name is in Properties.
- **Overflow is checked by image, not measured (Measured / Judgement):** the self-test asserts which blocks wrap and which scroll inside a box, that a chip is cut to its row at five widths, and that the long-content skill selects. It cannot lay out text, so that long words wrap inside their box and that the page is never wider than the screen is shown by the long-content images only. The scroll boxes are static, clipped stand-ins in the renders; real touch scrolling, the scroll indicator and pinch zoom were not tested.
- **Row name cut:** a 64-character name is cut with an ellipsis in its row and in the bar title; the full name is in Properties (decision 009).
- **Open accessibility and keyboard work:** listed under External review; none of it is tested live.
- **Text sizes:** Dynamic Type was not tested; at larger sizes the columns will need to collapse earlier.

## Related

- Story: [Browse skills](../stories/001-browse-skills.md)
- Story: [Read a skill and its files](../stories/002-read-a-skill.md)
- Story: [Find a skill](../stories/003-find-a-skill.md)
- Story: [Add a skill or a file](../stories/004-add-a-skill.md)
- Story: [Rename a skill or a file, and remove a file](../stories/005-edit-a-skill.md)
- Story: [Keep or discard unsaved changes](../stories/006-keep-or-discard-changes.md)
- Story: [Delete a skill](../stories/007-delete-a-skill.md)
- Story: [Recover from a failure](../stories/008-recover-from-a-failure.md)
- Story: [Edit a file in the editor](../stories/011-edit-a-file.md)
- Story: [Browse by tag](../stories/012-browse-by-tag.md)
- Story: [Copy a skill's text](../stories/013-copy-skill-text.md)
- Decision: [Agents keep the copy they were given](../decisions/002-agents-keep-the-copy-they-were-given.md)
- Decision: [Save explicitly](../decisions/003-save-explicitly.md)
- Decision: [Separate reading from editing](../decisions/004-separate-reading-from-editing.md)
- Decision: [Library, skills and skill: three columns that collapse to a stack](../decisions/005-three-columns-that-collapse-to-a-stack.md)
- Decision: [Save each file on its own](../decisions/006-save-each-file-on-its-own.md)
- Decision: [Open wide by default](../decisions/007-open-wide-by-default.md)
- Decision: [Tags and version come from front matter](../decisions/008-tags-and-version-come-from-front-matter.md)
