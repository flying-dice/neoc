---
type: design
---

# Skills window

Design handover for the Skills window, on the **UIKit baseline**: the design reference is a programmatic UIKit app, [prototype/uikit](../prototype/uikit/), run on an iOS 18 simulator. Every image on this page is a simulator screenshot of that app; none was drawn, rendered off screen or captured anywhere else. Next to each pair of images is a layout dump of the same screen (frames, fonts and resolved colours of every visible view), so a web build can be compared with it on anchors as well as pixels.

This replaces the earlier reference, a hand-built macOS SwiftUI prototype rendered with `ImageRenderer` (it is in git history). The reason for the change: the web build is meant to be built from [uikit-lit](https://github.com/flying-dice/uikit-lit), a mechanical port of UIKit for iOS and iPadOS 18 to Lit that is verified against probes of real UIKit on iOS 18 simulators. A design made from the same UIKit, on the same runtime and devices, can be compared with the web build mechanically: same classes, same metrics, same screenshots.

## The baseline

| | |
| --- | --- |
| Toolchain | Xcode 27.2 (27B52), Swift 5 mode, XcodeGen; deployment target iOS 18.0 |
| Runtime | iOS 18.2 simulator (`com.apple.CoreSimulator.SimRuntime.iOS-18-2`, 22C150). The kit's local probe notes that this runtime produces dumps identical to CI's iOS 18.6 apart from `systemVersion` |
| Devices | iPad Pro 13-inch (M4), 1032 × 1376 pt at 2x; iPhone 16 Pro, 402 × 874 pt at 3x. Portrait, plus one landscape state on each |
| Appearance | Light and dark (`xcrun simctl ui <udid> appearance`), default text size, no accessibility display settings |
| Status bar | `xcrun simctl status_bar … override --time 2026-11-29T09:41:00.000Z`, full bars, charged: the kit's capture clock. The simulator's region shows it as 09:41 |
| Colours, type, controls | UIKit's own: semantic system colours (`systemBackground`, `secondarySystemBackground`, `label`, `secondaryLabel`, `systemBlue` tint, `systemRed`), Dynamic Type text styles at the default size, SF Symbols, standard bars, lists, menus, alerts and sheets. Nothing is restyled for contrast and no standard control is hand-drawn |

The app is self-contained: `project.yml` (XcodeGen), `Sources/Engine/SkillsEngine.swift` (the rules, no UIKit), `Sources/Screens/*` (one controller per screen), `Sources/Shared/*`, `Tests/EngineTests.swift`, and `capture.sh`, which renders every image and dump. Build products and the generated `.xcodeproj` are not committed.

**Rerun the capture** (on your own booted iOS 18.x simulators):

```sh
cd apps/skills/requirements/prototype/uikit
PAD=<iPad Pro 13-inch (M4) udid> PHONE=<iPhone 16 Pro udid> ./capture.sh /tmp/skills-shots      # every state, light and dark
cp /tmp/skills-shots/skills-*.png /tmp/skills-shots/skills-*.dump.json ../../designs/images/
xcodebuild test -project SkillsReference.xcodeproj -scheme Skills -destination 'id=<udid>'       # the engine tests
```

Each state is reached with a launch argument (`-state <name>`, the table in `SkillsEngine.swift`); nothing is tapped or typed. The app writes its layout dump once the state has settled, and the script takes the screenshot when the dump appears.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The unit tests (`EngineTests`, 12 test cases, and `TouchFeedbackTests`, 4, all passing), a layout dump, or a simulator screenshot produced it. |
| **Reviewed** | An independent reviewer found or confirmed it. No reviewer was used for this pilot, so nothing new carries this label; the earlier design's reviewed findings are carried where they still apply. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.** The vault's stories and decisions; UIKit's own behaviour on the baseline above (where it differs from a decision, it is recorded as a finding below, not silently followed); Apple's documentation, fetched with Sosumi; the vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) for the patterns it names. Where the styleguide's tokens differ from UIKit's values (its darker blue and red), this reference shows UIKit's: the web build mirrors UIKit through the kit, and the colour choice is a separate decision (Known limits).

**Not tested:** Dynamic Type (every font is a text style and scales, but no larger size was captured), VoiceOver (labels are set and listed below, never heard), Bold Text, Increase Contrast, hardware keyboards, real devices, pointer input, user research and usability testing. The kit itself has no Dynamic Type, Bold Text or Increase Contrast, so a comparison with the web build is only meaningful at the default settings captured here. Live editing was not driven: the screenshots are states set by launch arguments, so typing, scrolling, drag selection and the menus' and sheets' animations are UIKit's but were not exercised here.

The design was made from the vault, not from the shipped app.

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

## Define

Principles (Judgement), unchanged from the earlier design:

1. Browse by group, compare in a list rich enough to choose from, then read ([decision](../decisions/005-three-columns-that-collapse-to-a-stack.md)).
2. Reading is the default and shows the skill as an agent will receive it, rendered or as source ([decision](../decisions/004-separate-reading-from-editing.md)).
3. Writing gets a full-screen editor, and saving is per file ([decision](../decisions/006-save-each-file-on-its-own.md)).
4. Say what an edit or delete will and will not do to agents that already have the skill ([decision](../decisions/002-agents-keep-the-copy-they-were-given.md)).
5. An error is one sentence under the field it is about, with an example.
6. Fewer columns at narrower widths, never fewer functions.
7. New for this baseline: **UIKit's answer first.** Each screen uses the UIKit class that does the job, in its standard appearance; anything composed is named below with the reason.

| Criterion | Tied to | Result |
| --- | --- | --- |
| Browse: sorting, front matter, row meta line, file counts | Story 001 | **Measured**, engine tests |
| Read: properties, Markdown blocks, file order, glyphs, line counts, Preview on choosing | Story 002 | **Measured**, engine tests |
| Search by name or description, case-insensitive, within the tag | Stories 003, 012 | **Measured**, engine tests |
| Add: name, path and description rules; one-sentence first error; quoting; selection; filters cleared | Story 004 | **Measured**, engine tests |
| Editor: Save gating, per-file save, blank SKILL.md, over-limit footer, renames | Stories 011, 005, 008 | **Measured**, engine tests |
| Discard asks only when changed | Story 006 | **Measured**, engine tests |
| Delete skill and file; SKILL.md never deleted | Stories 007, 005 | **Measured**, engine tests |
| Removed skill and removed file have their own messages | Story 008 | **Measured**, engine tests |
| Tags: flow, block, comma line, quotes, capitals; counts; fallbacks | Story 012 | **Measured**, engine tests |
| Copy takes the whole text with front matter; tile index stable; every tile glyph ≥ 3:1 in both appearances | Story 013, NFR | **Measured**, engine tests (18 tile checks) |
| Which blocks wrap and which scroll inside a box; chip rows never wider than their row | Decision 009 | **Measured**, engine tests |
| Every design state applies consistently (an open file belongs to the open skill, which is in the list) | All | **Measured**, engine tests |
| Nothing wider than the screen; long words wrap; names cut; code and tables scroll in a box | Decision 009, NFR | **Measured by image** and dump (longcontent states) |
| Layout, controls and type are UIKit's | Principle 7 | **Measured** by the dumps (class names, text styles, colours) |
| Only rows that act highlight under a finger: Library and skill rows, file rows and Add File; not Properties, Tags, the Preview/Source row, the body or a sheet's rows | Decision 011; stories 001, 002, 004, 005 | **Measured**, `TouchFeedbackTests` (the controllers' `shouldHighlightItemAt` asked of every row) and the `touch-highlight-file` image |
| Keyboard, VoiceOver announcements, Dynamic Type | Accessibility NFR | **Not tested** |

## The design

<img src="images/skills-pad-main-light.png" width="520" alt="iPad Pro 13-inch portrait, light: the Library sidebar with All Skills and eight tags, the list of seven skills with tiles, meta lines, descriptions and versions, and code-review open on Preview with its Properties and Files cards and the rendered text">
<img src="images/skills-pad-main-dark.png" width="520" alt="The same, dark">

<img src="images/skills-pad-landscape-light.png" width="720" alt="iPad Pro 13-inch landscape, light: the same three columns with a wider skill column">

<img src="images/skills-phone-library-light.png" width="200" alt="iPhone 16 Pro: the Library as the first screen of the stack, with a large title, rows with counts and disclosure indicators">
<img src="images/skills-phone-list-light.png" width="200" alt="iPhone: the skill list, back to Skills, Add, the search field and inset-grouped rows with versions and chevrons">
<img src="images/skills-phone-main-light.png" width="200" alt="iPhone: code-review with Preview and Source, Properties, Files and the rendered text on the white ground">
<img src="images/skills-phone-main-dark.png" width="200" alt="The same, dark">

<img src="images/skills-pad-source-dark.png" width="360" alt="iPad, dark, Source: the Files card first, then the numbered SKILL.md on the ground">
<img src="images/skills-phone-file-light.png" width="200" alt="iPhone: template.md pushed inside release-notes, the back button named for the skill">
<img src="images/skills-phone-menu-light.png" width="200" alt="iPhone: the More menu open under its button: Copy, Add File…, Rename Skill…, Delete Skill in red">
<img src="images/skills-pad-menu-light.png" width="360" alt="iPad: the More menu without Copy, which is a bar button at regular width">

<img src="images/skills-phone-editor-light.png" width="200" alt="iPhone: the full-screen editor on SKILL.md: Cancel, the path, Save unavailable, Write and Preview, monospaced text, counts in the toolbar">
<img src="images/skills-phone-editor-discard-dark.png" width="200" alt="iPhone, dark: the discard action sheet: the message, Discard Changes in red, Keep Editing">
<img src="images/skills-pad-editor-discard-light.png" width="360" alt="iPad: the same action sheet as a popover from Cancel, without a Keep Editing button">
<img src="images/skills-phone-newskill-error-light.png" width="200" alt="iPhone: the New Skill sheet at the medium detent with a name that has a space: the name is red and one red sentence under the card gives the rule and an example; Add is unavailable">
<img src="images/skills-phone-delete-skill-dark.png" width="200" alt="iPhone, dark: the delete alert naming release-notes, with Cancel and Delete in red">

More states, each in light and dark (replace `light` with `dark`), each on both devices (replace `phone` with `pad`) unless marked:
[Source](images/skills-phone-source-light.png),
[a file pushed](images/skills-pad-file-light.png),
[no front matter](images/skills-phone-nofm-light.png),
[a tag chosen](images/skills-phone-list-tag-light.png),
[no results](images/skills-phone-search-none-light.png),
[empty](images/skills-phone-empty-light.png),
[loading](images/skills-phone-loading-light.png),
[load failed](images/skills-phone-loadfail-light.png),
[Copied](images/skills-phone-copied-light.png),
[editor Preview](images/skills-phone-editor-preview-light.png),
[refused save](images/skills-phone-editor-refused-light.png),
[over the limit](images/skills-phone-editor-overlimit-light.png),
[new skill](images/skills-phone-newskill-light.png),
[new file error](images/skills-phone-newfile-error-light.png),
[rename skill](images/skills-phone-rename-light.png),
[delete file](images/skills-phone-delete-file-light.png),
[landscape](images/skills-phone-landscape-light.png),
[iPad with UIKit's automatic display mode](images/skills-pad-automatic-light.png) (iPad only; see Findings).

**A pressed row** (decision 011). The finger is down on template.md and not yet lifted: the row shows the list cell's own highlighted background. It is a press, not a selection, and nothing has opened. Only rows that act show this; touching Properties, the Preview and Source row or the text shows nothing. The state sets the cell's public `isHighlighted` as UIKit does on touch-down, after asking the controller's `shouldHighlightItemAt`; nothing is tapped.

<img src="images/skills-phone-touch-highlight-file-light.png" width="200" alt="iPhone, light: release-notes with the template.md row in the Files card pressed: its background is the list's darker highlight grey; nothing else is highlighted">
<img src="images/skills-phone-touch-highlight-file-dark.png" width="200" alt="The same, dark: the pressed row is a lighter grey than the card">
<img src="images/skills-pad-touch-highlight-file-light.png" width="360" alt="iPad, light: the same pressed file row in the skill column; the grey release-notes row in the list is its selection, not a press">

**Long content** (decision 009). One skill with a 64-character name, a description that is one long URL, a tag too long for any chip, a long file path, a very long unbroken word, a long URL in the text, a wide code line and a wide table. Nothing is wider than the screen: prose wraps inside the word, the name is cut in the bar and wraps in Properties, the tag chip is cut with an ellipsis, the file name is cut in the middle so `.md` stays, and the code block and table keep their lines inside a box that scrolls sideways. Source wraps every line and keeps its number beside its first row.

<img src="images/skills-phone-longcontent-light.png" width="200" alt="iPhone, light: the long-content skill: the name cut in the bar with a bare back chevron, wrapped in Properties; the URL description wrapped; the long tag chip cut with an ellipsis; the long path cut in the middle">
<img src="images/skills-phone-longcontent-source-light.png" width="200" alt="iPhone, light, Source: every long line wraps and keeps its number">
<img src="images/skills-phone-longcontent-code-light.png" width="200" alt="iPhone, light, wide.md on Preview: the code line and the table cut at the edge of their boxes, the prose around them wrapped">
<img src="images/skills-phone-longcontent-list-light.png" width="200" alt="iPhone, light: the list with the 64-character name and the long tag cut with an ellipsis in the row">
<img src="images/skills-pad-longcontent-light.png" width="360" alt="iPad: the same skill in the three columns">

### Screens and the UIKit classes (the spec for the web mirror)

Each line names the UIKit class and configuration; the kit's element for it is in brackets where the kit has one.

| Screen or part | UIKit | Notes |
| --- | --- | --- |
| Window | `UISplitViewController(style: .tripleColumn)`, `preferredDisplayMode = .twoBesideSecondary`, `preferredSplitBehavior = .tile`, `primaryBackgroundStyle = .sidebar` [`ui-split-view-controller split-style="tripleColumn"`] | Each column is a `UINavigationController`. Compact width collapses into one stack (`topColumnForCollapsingToProposedTopColumn` picks the column the state is in) |
| Library | `UICollectionView` with `UICollectionLayoutListConfiguration(appearance: .sidebar)`, `headerMode = .supplementary`; cells `UIListContentConfiguration.cell()` with an SF Symbol (`square.stack.3d.up`, `tag`), the count as `secondaryText` side by side; headers `.header()` [`ui-collection-view list-appearance="sidebar"`] | Large title "Skills" (`prefersLargeTitles`). Compact: a disclosure indicator on each row, no selection kept |
| Skill list | `UICollectionView`, `.insetGrouped`, one section with a `.header()` count ("7 SKILLS"); `UISearchController` in the navigation item, `preferredSearchBarPlacement = .stacked`, `hidesSearchBarWhenScrolling = false`; Add is `UIBarButtonItem(systemItem: .add)` | Row: a custom `UIContentConfiguration` (below) plus `UICellAccessory.label` for the version and `.disclosureIndicator()` when compact. Selection is the list cell's standard selected background |
| Skill row | `SkillRowConfiguration`: a 29 pt tile `UIImageView`, then Body name (1 line), Footnote meta (1 line), Subheadline description (2 lines), the last two `secondaryLabel`, 2 pt apart, 10 pt top and bottom, separator from the text's leading edge | Composed because `UIListContentConfiguration` has one secondary text and the three lines must truncate separately |
| Empty, no results, loading, load failed | `UIContentUnavailableConfiguration.empty()` with a symbol, text, secondary text and a filled button (No Skills / Add Skill…; Skills Didn't Load / Try Again); `.search()` with "No Results for “…”"; `.loading()` with "Loading Skills…" [`ui-content-unavailable-view`] | Set through `contentUnavailableConfiguration` on the list's controller; the detail shows "No Skill Selected" the same way |
| Skill (reading) | One `UICollectionView` of `.insetGrouped` list sections on `systemBackground`: a `UISegmentedControl` (Preview, Source) in a cell with `.clear()` background; **Properties** (`.valueCell()` rows, value wraps; the Tags row's chips are `UIButton.Configuration.gray()`, `.small`, `.capsule`); **Files** (`.subtitleCell()` with the file's symbol, middle truncation, line count, disclosure indicator; "Add File…" in the tint); the body in a cell with `.clear()` background | Card rows use `UIBackgroundConfiguration.listCell()` with `secondarySystemBackground` (decision 010); on the rows that act (files, Add File…) a `configurationUpdateHandler` sets that grey for the resting state only, so the list's highlighted and selected backgrounds show. Headers `.header()`, footers `.footer()` |
| Bar | Copy (`doc.on.doc`) at regular width only, Edit (plain), More (`ellipsis.circle` with a `UIMenu`) as `rightBarButtonItems` | Compact: Copy is the menu's first item |
| More menu | `UIMenu` of `UIAction`s: [Copy], Add File…, Rename Skill…, Delete Skill (`.destructive`), or for a file [Copy], Rename File…, Delete File [`ui-menu`] | Opened from its bar button as a pull-down |
| Rendered Markdown | A vertical `UIStackView`: `UILabel`s in Title 2 bold (H1), Title 3 semibold (H2), Headline (H3), Body (paragraphs, word wrap, which breaks inside a word only when it must), bullets as Body with a hanging indent; inline bold, italic, code and links from `AttributedString(markdown:)`; a code block or table is a `UIScrollView` (horizontal) holding a monospaced 15 pt label in a `secondarySystemBackground` box, radius 8 | The body's edges line up with the cards' edges |
| Source | A vertical `UIStackView` of rows: the line number (monospaced digits, `secondaryLabel`, right-aligned, hidden from VoiceOver) and the line (monospaced 15 pt, character wrap) | Files card first, no Properties, so the cards never move between tabs (decision 010) |
| File pushed | A second reading controller pushed on the skill's navigation controller; the back button is UIKit's, titled with the skill or "Back" or a bare chevron when it does not fit | Back returns to SKILL.md |
| Editor | `UINavigationController`, `modalPresentationStyle = .fullScreen`; Cancel (`systemItem: .cancel`), the path as title, Save (`style: .done`, disabled until it can save); a `UISegmentedControl` (Write, Preview) for Markdown; `UITextView` (monospaced 15 pt, no autocapitalisation, correction or smart punctuation, text at the 16 pt margin); the counts or the reason in a `UIToolbar` label, red when over the limit | `isModalInPresentation` so it cannot be swiped away |
| Refused save | A banner above the text: a `UIListContentView` (`exclamationmark.triangle.fill` in `systemRed`, Subheadline) on a `secondarySystemBackground` card, radius 10 | UIKit has no banner; composed from the list's own content view |
| Discard | `UIAlertController(preferredStyle: .actionSheet)`: message "You have unsaved changes to …", Discard Changes (`.destructive`), Keep Editing (`.cancel`); `popoverPresentationController.barButtonItem` = Cancel [`ui-alert-controller`, `ui-popover`] | Regular width: a popover from Cancel without the cancel action |
| New Skill, Rename Skill, New File, Rename File | `UINavigationController` presented `.formSheet` (`preferredContentSize` 540 × 340), detents `.medium()` and `.large()` on iPhone; an `.insetGrouped` list of rows with a 104 pt label and a `UITextField` (no capitalisation, correction or smart punctuation, clear button while editing); the hint or the first error in the section `.footer()`, the error in `systemRed` with the field's text red; Cancel and Add or Save (`.done`, disabled until valid) [`ui-sheet`] | The first field takes focus when the sheet opens (not in the captures: see Known limits) |
| Delete | `UIAlertController(preferredStyle: .alert)`: "Delete “…”?", the message, Cancel (`.cancel`) and Delete (`.destructive`) | |
| Touch feedback | `collectionView(_:shouldHighlightItemAt:)` on every list: true for every Library and skill row; on the skill, true (and `shouldSelectItemAt` true) only for file rows and Add File…; false on the sheets, whose lists also set `allowsSelection = false` (decision 011). The highlight waits for the finger to rest about 150 ms (`delaysContentTouches`, UIKit's default in a scroll view, which the kit copies): the platform's behaviour, not to be tuned or restyled | The web build found every row lit under a finger, which read as a stuck press (Findings) |
| Copied | A capsule of `UIBlurEffect(.systemThickMaterial)` with a `UIListContentView` (green `checkmark.circle.fill`, "Copied", Subheadline semibold), 24 pt above the reading view's bottom safe area, announced, gone after 1.6 s | UIKit has no toast; the one freely composed view |

**Measured by dump** (iPad portrait unless stated; `skills-pad-main.dump.json` and its neighbours): columns 320 (Library) + 375 (list) + 336.5 (skill) in portrait, 320 + 375 + 680.5 in landscape; navigation bars 50 pt on iPad and 44 pt on iPhone; sidebar and list rows 44 pt; section headers 39 pt with Footnote caps; the segmented control 32 pt high; the skill row 98.5 pt with a two-line description and the 29 pt tile; text styles as listed in the table. iPhone content inset 20 pt from the screen edge, iPad 16 pt within the column.

**Selection rule** (`NAV-02`, **Measured**): the open skill is always in the list. Choosing a tag that excludes it closes it; adding a skill clears any search and tag that would hide it; a tag nobody carries any more returns to All Skills.

## Findings: where UIKit's native behaviour differs from the earlier design

Each is recorded, not silently followed. Decisions 001 to 011 stand; the ones a finding touches say so.

| Finding | Evidence | Disposition |
| --- | --- | --- |
| **Three columns on an iPad in portrait.** With `preferredDisplayMode = .automatic`, UIKit shows only the skill on the 13-inch iPad in portrait (1032 pt) and hides both the Library and the list behind the sidebar button. Decision 005 asks for three columns from 900 pt, so the reference sets `.twoBesideSecondary`; UIKit then gives the skill only 336.5 pt, narrower than a phone, because the Library (320) and the list (375) keep their default widths | **Measured**: `skills-pad-main` and `skills-pad-automatic` images and dumps | Decision needed (Known limits): keep three columns from 900, or follow UIKit (two columns, or one, in iPad portrait) |
| The Library can be hidden at every width: UIKit adds the sidebar toggle to the Library column on its own | **Measured** (image) | Answers the index's open question "Should the sidebar be hideable at wide widths too?" in UIKit's favour; still to be confirmed by the owner |
| The selected skill row is UIKit's grey selected background, not a tint fill, and the selected Library row is the sidebar's tinted rounded selection | **Measured** (image) | Accepted: the platform's look |
| Section headers are uppercased Footnote ("PROPERTIES", "7 SKILLS"), and the sidebar headers are UIKit's | **Measured** (dump) | Accepted |
| The long tag in the sidebar wraps its count to a second line instead of truncating the tag | **Measured** (`skills-pad-longcontent`) | Accepted: `prefersSideBySideTextAndSecondaryText` stacks when the two do not fit |
| Scroll indicators show only while scrolling, so a code block or table at rest is cut at its box's edge with no indicator; the earlier design drew one | **Measured** (longcontent-code images) | Accepted: the cut glyph shows there is more. Decision 009's "with the scroll indicator showing there is more" is true while scrolling only |
| The navigation title is cut at the tail, not in the middle, for a long file path; the back button becomes "Back" or a bare chevron when the skill's name does not fit | **Measured** (longcontent images) | Accepted: UIKit's bar. The earlier design cut paths in the middle in the bar |
| The status bar on iPhone in landscape is hidden by the system | **Measured** (`skills-phone-landscape`) | Accepted |
| On iPhone the sheets open at the medium detent (half the screen) and can be pulled to large | **Measured** (image) | Accepted: UISheetPresentationController |
| Tint and red are UIKit's `systemBlue` and `systemRed`, not the styleguide's darker accessible tokens | **Measured** (dumps: `#007AFF`) | Decision needed (Known limits) |
| **Every row highlights under a finger unless the app says otherwise.** UIKit's list highlights any row on touch-down, even one whose `shouldSelectItemAt` is false, so the Properties rows, the segmented row and the body lit up though they do nothing. The web build (uikit-lit) found the same on a touch screen: it read as a stuck long press | **Measured**: the web build on touch; `TouchFeedbackTests` | Decision 011: `shouldHighlightItemAt` answers true only for rows that act; the sheets set `allowsSelection = false` |
| **A card row with a fixed background never shows its highlight.** The Files card's rows set `secondarySystemBackground` on their background configuration (decision 010); pressed, the cell reported `isHighlighted == true` but stayed grey, because a colour set on the configuration overrides the state's | **Measured**: a console log of the cell's state and the first `touch-highlight-file` capture | Fixed in the reference: the grey is set for the resting state only (`configurationUpdateHandler`), so the list's own highlight shows. The resting images are unchanged |
| A sheet's single text field, a toast and a banner have no UIKit control; the toast and the banner are composed (table above) | Judgement | Accepted, named |

## Verify

**Unit tests (Measured):** `xcodebuild test` on the iPhone 16 Pro simulator (iOS 18.2): 16 test cases, 0 failures: 12 in `EngineTests` and 4 in `TouchFeedbackTests`, which loads the Library, list, skill and sheet controllers off screen and asks their `collectionView(_:shouldHighlightItemAt:)` about every row they show (no UI automation). They carry over the earlier self-test's story checks (browse, read, search, add, edit, rename, discard, delete, failure, tags, copy, tiles, overflow rules) and add the design states' consistency. What they cannot show: anything about layout, wrapping inside a box, the platform controls or the appearance; those are in the images and dumps only.

**Images (Measured):** 28 states on iPad (26, the automatic-display-mode comparison and the pressed row) and 30 on iPhone, each in light and dark: 116 screenshots. Each was looked at. Layout dumps: one per state and device (from the light run; colours in it are light), 58 files, `skills-<device>-<state>.dump.json` beside the images. The dump format: `screen`, `scale`, `orientation`, `horizontalSizeClass`, `systemVersion`, then `windows`, a tree of views with `class`, `frame` (screen points), `backgroundColor`, `cornerRadius`, and for labels `text`, `font` (name, size, weight, text style) and `color`; for images the SF Symbol name and tint; for text fields, text views and segmented controls their content. Hidden, transparent and empty views are left out.

**Re-rendering is reproducible to a small noise floor (Measured).** Rendering the committed Swift again on new simulators gave the same pixels for 98 of the 112 images and the same bytes for 54 of the 56 dumps; the rest differed only in the home indicator strip (it adapts to what is behind it, up to about 7,600 pixels in a strip 11 px high), the loading spinner's frame, the Dynamic Island area of one phone image, and an off-screen section background's frame in one dump. An image is replaced only when it differs beyond that.

**Live input:** not driven. The menu states are opened by the same private call the kit's probe uses (`_presentMenuAtLocation:`), and the sheets are captured without the keyboard.

## Handoff specs

- **Layout:** the UIKit table above is the spec. In the kit: `ui-split-view-controller split-style="tripleColumn"`, `ui-collection-view list-appearance="sidebar"` and `"insetGrouped"`, `ui-collection-view-list-cell` with accessories, `ui-search-bar`, `ui-segmented-control`, `ui-content-unavailable-view`, `ui-menu`, `ui-alert-controller`, `ui-popover`, `ui-sheet`. Compare a web state with the image of the same name and with its dump's frames.
- **Keyboard and assistive technology (Judgement, untested):** Return adds or saves in a sheet; Escape cancels and means Keep Editing; ⌘S saves, ⌘N adds a skill, ⌘E edits; arrow keys move through the Library, list and file rows; focus goes to the first field when a sheet opens and returns to its button when it closes; save, delete, copy and errors are announced (the reference posts announcements for Copied and a refused save); each error is the field's accessibility label; line numbers are hidden from VoiceOver.
- **Long content (decision 009):** in a web port, `min-width: 0` on every flex or grid child that holds text, `overflow-wrap: anywhere` on prose, source and Properties values, one-line ellipsis on names, chips and titles (middle cut for file names in rows), `overflow-x: auto` on code and table boxes, and no `overflow-x: hidden` on the page. Keep pinch zoom.
- **Editing fields:** names and paths are identifiers: no auto-capitalisation, correction or smart punctuation.

## Known limits and decisions needed

- **Three columns in iPad portrait (decision 005):** see Findings. With three columns the skill is 336.5 pt wide at 1032; UIKit's own default would show fewer columns. Owner to decide whether the 900 pt threshold stands.
- **Colour tokens:** UIKit's `systemBlue` and `systemRed` are lighter than the styleguide's accessible blue and red. The reference follows UIKit (so the web build compares with the kit mechanically); whether the web build should then override them is a separate decision. Text contrast on these colours was not measured for this baseline.
- **Keyboard in captures:** the sheets are captured without the software keyboard because whether it shows depends on the simulator's hardware-keyboard setting; in use the first field is focused. The kit draws a keyboard skeleton instead.
- **Dynamic Type, Bold Text, Increase Contrast:** not captured; the kit has none of them, so the comparison is at the default size only. At larger sizes the columns will need to collapse earlier.
- **VoiceOver:** labels and announcements are set in the reference, not tested.
- **Touch feedback:** a screenshot cannot show a touch. The pressed-row image sets the highlighted state directly; the 150 ms rest before the highlight, a scroll that cancels it, and the feel on a real device were not tested (no real device was used). The delegate answers are unit-tested.
- **Status and age, Download, writing aids:** unchanged from the earlier design (owner's reference showed Published/Drafts, "updated 3d ago" and Download; Markdown formatting bar and malformed front matter warnings are open).
- **Long names:** a 64-character name is cut in the list, in the bar and in the back button; the full name is in Properties.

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
- Decision: [Long content stays inside its box](../decisions/009-long-content-stays-inside-its-box.md)
- Decision: [Reading text sits on white, the cards above it](../decisions/010-reading-text-sits-on-white.md)
- Decision: [Only rows that act respond to a touch](../decisions/011-only-rows-that-act-respond-to-a-touch.md)
