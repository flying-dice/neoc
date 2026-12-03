# Skills (web): mapping to UIKit

The Skills page is built with [uikit-lit](https://github.com/flying-dice/uikit-lit), a port of UIKit (iOS / iPadOS 18) to
Lit web components, in plain TypeScript that reads as the Swift UIKit app would: view controllers, diffable data
sources, list content configurations, Auto Layout, `UIAlertController`, and no CSS of its own. The design reference is
the UIKit app in [requirements/prototype/uikit](requirements/prototype/uikit) (iOS 18.2, iPad Pro 13-inch (M4) and
iPhone 16 Pro). Phase 1 built the page from the vault's design; phase 2 compares it with the reference's screenshots and
layout dumps and mirrors its files.

```
bun run build          # vite build (the kit compiled from its TypeScript, see "The kit dependency")
bun run typecheck      # vite build + tsc
bun run test           # the state and model unit tests (bun test)
bun run test:ui        # headless checks: layout, states, focus, keyboard, overflow, the sandboxed frame
bun run check:css      # no app CSS outside the allowlist below; no vos kit tokens in the built page
```

## The kit dependency

`package.json` depends on `"uikit-lit": "github:flying-dice/uikit-lit#1669306"` (bun.lock pins the commit). The kit is
not on npm and `dist/` is not committed, so the page compiles the kit's TypeScript: `vite.config.ts` (`uikit`, shared
with `ui/vite.config.ts`) asks for the kit's `source` export condition, and `tsconfig.json` sets
`customConditions: ["source"]`. Lit's reactive properties need `useDefineForClassFields: false`, and Vite does not read
a tsconfig for files inside node_modules, so `uikit.oxc` sets the same thing for every file (set public class fields,
remove fields without an initializer) and the dev server does not pre-bundle the kit. Without it, the kit installed
from GitHub renders empty lists with no error, while a linked kit (outside node_modules) works.

Developing against a local kit checkout (local only, never committed):

```
cd ~/Projects/uikit-lit-skills && bun link         # once: register the checkout (npm run build there is optional)
cd <neoc>/apps/skills && bun link uikit-lit         # node_modules/uikit-lit → the checkout; package.json is untouched
bun install                                         # back to the GitHub dependency
```

## Files

Every Swift file of the reference has a TypeScript file of the same name (`src/Screens/*`, `src/Shared/*`); the
engine is `src/lib`. The notes say what reads differently.

| Swift (`requirements/prototype/uikit/Sources/`) | TypeScript (`src/`) | Kit classes | Notes |
| --- | --- | --- | --- |
| `App/App.swift` (`AppDelegate`, `SceneDelegate`, `LaunchOptions`) | `main.ts`, `App/AppDelegate.ts`, `App/SceneDelegate.ts` | `UIWindow` (the page's own window: `<ui-window>` in `<body>`) | The window's style is the host's theme (`vos.host.theme`), not the OS's; the idiom is phone for a phone-sized touch screen, else pad. Launch arguments (`-state`) are the capture harness's job (scratch), not the app's |
| none | `App/HostBridge.ts` | | The host's `RPC` / `vos` globals: backend calls, theme, links, tracing |
| `Screens/RootSplitViewController.swift` | `App/RootSplitViewController.ts` | `UISplitViewController(style: .tripleColumn)`, `.twoBesideSecondary`, `.tile`, `.sidebar`; `UIAlertController(.alert)` | UIKit collapses the three columns into the primary's stack (`topColumnForCollapsingToProposedTopColumn`); the kit's split view shows a `.compact` column instead, so the compact stack is its own controllers kept in step with the state. Presentations go from the visible column's navigation controller (the kit's split view is not a presenter) |
| `Screens/LibraryViewController.swift` | `Screens/LibraryViewController.ts` | `UICollectionViewCompositionalLayout.list(.sidebar)`, `.cell()` with `secondaryText` side by side, `.header()` | Compact: `.insetGrouped` with disclosure indicators |
| `Screens/SkillListViewController.swift` | `Screens/SkillListViewController.ts` | `.list(.insetGrouped)`, `UISearchController` (`.stacked`), `UIBarButtonItem(systemItem: .add)`, `UICellAccessory.label`, content-unavailable configurations | The version label's font is Footnote (the kit's label accessory takes a text style, not `monospacedDigitSystemFont`) |
| `Shared/SkillRow.swift` | `Shared/SkillRow.ts` | `UICollectionViewListCell` subclass, Auto Layout, `UIStackView`, `UILabel` | The reference is a `UIContentConfiguration`; here the cell holds the views. Its separator starts at the content margin: the kit has no `separatorLayoutGuide` |
| `Shared/IconTile.swift` | `Shared/IconTile.ts` | `UIGraphicsImageRenderer`, `UIBezierPath(roundedRect:)`, `UIImageAsset` | The kit's `UIColor` has no `getRed`: the resolved colour string is parsed for the contrast choice |
| `Screens/SkillDetailViewController.swift` | `Screens/SkillDetailViewController.ts` | compositional `.insetGrouped` sections on `systemBackground`, `.valueCell()`, `.subtitleCell()` with `byTruncatingMiddle`, `UIBackgroundConfiguration.listCell()`, `UIBarButtonItem(menu:)` | A pushed file returns to SKILL.md when its controller leaves the stack (`isMovingFromParent` in Swift) |
| `Shared/Pieces.swift` (+ the cells at the end of SkillDetailViewController.swift) | `Shared/Pieces.ts` | `SegmentCell`, `TagsCell` + `TagChipsView` (`UIButton.Configuration.gray()`), `BodyCell`, `BannerView` and `ToastView` (`UIListContentView`, `UIVisualEffectView`) | The chips stay on one row and shrink (the reference flows them onto more rows) |
| `Shared/MarkdownView.swift` | `Shared/MarkdownView.ts` | `UIStackView` of `UILabel`s, `NSParagraphStyle` tab stops, `UIScrollView` (`ScrollBox`), `SourceLinesView` | `ScrollBox` sets `contentSize` from the label's fitting size (the kit's scroll view has no content layout guide). A paragraph with an address opens it through the host on a tap |
| `Screens/EditorViewController.swift` | `Screens/EditorViewController.ts` | `.fullScreen`, `UITextView`, `UIBarButtonItem(customView:)` in the toolbar, `UIAlertController(.actionSheet)` from Cancel, `UIKeyCommand` | Bottom pinned to `keyboardLayoutGuide` |
| `Screens/FormSheetViewController.swift` | `Screens/FormSheetViewController.ts` | `.formSheet` 540 × 340, detents `.medium()` / `.large()`, `TextFieldCell` (104 pt label + `UITextField`) | |
| `Engine/SkillsEngine.swift` | `lib/skill.ts`, `lib/skills.ts`, `lib/fakeApi.ts` | none (DOM-free) | The backend is the host's bus, so the state class makes calls that answer with every skill |
| `Tests/EngineTests.swift` | `lib/skill.test.ts`, `lib/skills.test.ts` | | bun test |
| `Shared/LayoutDump.swift`, `capture.sh` | none in the repo | | The web capture and comparison harness lives in the scratchpad (`skills-uikit-diff/harness`): Playwright WebKit at the device size, pixelmatch, anchors from the dumps |

## Touch feedback

Decision 011 ([Only rows that act respond to a touch](requirements/decisions/011-only-rows-that-act-respond-to-a-touch.md)),
with native delegate calls only:

| Screen | Swift reference | TypeScript page |
| --- | --- | --- |
| Library, skill list | `collectionView(_:shouldHighlightItemAt:)` true for every row (each opens something) | UIKit's default (every row highlights), the same result |
| Skill detail | `shouldHighlightItemAt` and `shouldSelectItemAt` true only for file rows and Add File; Properties, Tags, the Preview/Source row and the body never highlight | `shouldHighlightItemAt`, the same rows |
| Form sheets | `allowsSelection = false`, and `shouldHighlightItemAt` false: the rows only host text fields | `allowsSelection = false` |

The highlight waits for the finger to rest about 150 ms (`delaysContentTouches`), so a scroll never flashes the row it
starts on: UIKit's default in a scroll view, which the kit copies; not something to tune or restyle. The reference
tests the delegate answers in `Tests/TouchFeedbackTests.swift`; its `touch-highlight-file` state shows a file row
pressed (the cell's `isHighlighted`), not selected. In the reference, a Files card row with a fixed
`secondarySystemBackground` stayed grey when highlighted, so the acting card rows set the grey for the resting state
only (`configurationUpdateHandler`) and let the list cell draw its highlighted and selected backgrounds.

## Comparison with the reference

Phase 2 renders every reference state (`designStates` in `SkillsEngine.swift`) headlessly in Playwright WebKit in a
`<ui-window device="iPad Pro 13-inch (M4)">` / `"iPhone 16 Pro"` at the screenshot's scale, with the kit's local Apple
fonts and symbols, and compares it with the simulator screenshot (pixelmatch, threshold 0.1) and with the layout dump
(each label's leading edge and vertical centre). The harness is not in the repo (it needs the Apple assets and
pixelmatch, which stay local); it lives in the scratchpad `skills-uikit-diff/harness`.

Known differences left, and why:

- **Collapse.** UIKit collapses the three columns into the primary's stack; the kit shows a `.compact` column, so this
  page keeps its own compact controllers. Same screens, different mechanism.
- **Dynamic Island.** The kit draws it on an iPhone 16 Pro window; simulator screenshots leave it out.
- **Status bar date** (Sun 29 Nov against the simulator's Wed 29 Nov) and **the sidebar of an empty Library in dark**
  (black in UIKit, the sidebar colour here).
- **Tag chips flow.** The reference flows chips onto more rows; here they stay on one row and shrink.
- **Row separator.** The reference starts a skill row's separator at its text (`separatorLayoutGuide`); the kit has no
  such guide, so it starts at the content margin.
- **Version label font.** `monospacedDigitSystemFont` Footnote in the reference; Footnote here (the kit's label accessory
  takes a text style).

## Differences and why

- **Bridge.** The backend is the host's bus (`RPC.send_request`), not a local engine; every change answers with all the
  skills. Theme and links come from the host (`vos.host.theme`, `vos.host.open_link`).
- **Compact column.** A triple-column split's compact column holds its own controllers, so the compact stack has its
  own `LibraryViewController`, `SkillListViewController` and `SkillDetailViewController` instances, kept in step with
  the window's state.
- **Store.** `lib/skills.ts` holds the window's state and tells its observers after each change (`observe`), as a
  Swift store posts a change notification.

## CSS allowlist

Explicit style calls in `src/` that mirror an explicit Swift call. `scripts/check-no-app-css.ts` reads this table:
every match of `<style`, `` css` ``, `style=`, `.style`, `setProperty('--`, `adoptedStyleSheets`, `!important`, a
`.css` import and similar in `src/` must be listed here as `path:line`, and every entry must still match.

| Where | Mirrors (Swift) |
|---|---|

None: every look comes from kit APIs.
