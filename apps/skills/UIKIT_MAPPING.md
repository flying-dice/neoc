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

`package.json` depends on `"uikit-lit": "github:flying-dice/uikit-lit"` (bun.lock pins the commit). The kit is not on
npm and `dist/` is not committed, so the page compiles the kit's TypeScript: `vite.config.ts` asks for the kit's
`source` export condition and `tsconfig.json` sets `customConditions: ["source"]` and `useDefineForClassFields: false`
(Lit's reactive properties need it). That condition is a kit change on the `skills-adoption` branch; until it is on
GitHub, a fresh install builds only with a local link (below).

Developing against a local kit checkout (local only, never committed):

```
cd ~/Projects/uikit-lit-skills && bun link         # once: register the checkout (npm run build there is optional)
cd <neoc>/apps/skills && bun link uikit-lit         # node_modules/uikit-lit → the checkout; package.json is untouched
bun install                                         # back to the GitHub dependency
```

## Files

| Web (`src/`) | Kit classes | UIKit reference (`requirements/prototype/uikit/Sources/`) |
| --- | --- | --- |
| `main.ts`, `App/AppDelegate.ts` | | `App/App.swift` (`@main`, scene connection) |
| `App/SceneDelegate.ts` | `UIWindow` (the page's own window: `<ui-window>` in `<body>`), `userInterfaceStyle` from `vos.host.theme`, `userInterfaceIdiom` | `App/App.swift` (scene delegate) |
| `App/HostBridge.ts` | | none: the host's `RPC` / `vos` globals (the backend calls, links, tracing) |
| `App/SkillsSplitViewController.ts` | `UISplitViewController(style: .tripleColumn)`, column width fractions, `preferredSplitBehavior`, the `.compact` column's `UINavigationController` | `Screens/RootSplitViewController.swift` |
| `Screens/Library/LibraryViewController.ts` | `UICollectionView` + `UICollectionLayoutListConfiguration(.sidebar / .insetGrouped)`, `sidebarCell` / `sidebarHeader`, `UICellAccessory.label`, `UIContentUnavailableConfiguration` | `Screens/LibraryViewController.swift` |
| `Screens/SkillList/SkillListViewController.ts` | `.insetGrouped` list, `subtitleCell` rows, `UISearchController`, `UIBarButtonItem(systemItem: .add)`, `.loading()` / `.search()` / `.empty()` | `Screens/SkillListViewController.swift`, `Shared/SkillRow.swift` |
| `Shared/SkillTile.ts` | `UIGraphicsImageRenderer`, `UIBezierPath(roundedRect:)`, `UIImageAsset` | `Shared/IconTile.swift` |
| `Screens/SkillDetail/SkillDetailViewController.ts` | compositional layout with plain and inset-grouped sections, `UIBackgroundConfiguration.listCell()`, `UIBarButtonItem(menu:)`, `UIMenu` | `Screens/SkillDetailViewController.swift` |
| `Screens/SkillDetail/DetailCells.ts` | `UICollectionViewListCell` subclasses with Auto Layout: `UISegmentedControl`, a property row (`UIStackView`, `UILabel`), the body | `Shared/Pieces.swift` |
| `Shared/MarkdownView.ts` | `UIStackView` of non-editable `UITextView`s (`NSAttributedString`, `NSParagraphStyle` tab stops, links through the delegate), code and tables in a horizontal `UIScrollView` sized by `sizeThatFits` | `Shared/MarkdownView.swift` |
| `Shared/SourceView.ts` | one non-editable `UITextView`, numbered lines with a hanging indent | `Shared/MarkdownView.swift` (source) |
| `Screens/Editor/EditorViewController.ts` | `UINavigationController`, `.fullScreen`, `UITextView` (no autocorrection or spell checking), `UIKeyCommand` (⌘S, Escape), Auto Layout to `keyboardLayoutGuide` | `Screens/EditorViewController.swift` |
| `Screens/NameSheet/NameSheetViewController.ts` | `.formSheet` / `.pageSheet`, `UITextField` in a list cell, footer `UIListContentConfiguration` in red for an error | `Screens/FormSheetViewController.swift` |
| `Shared/Alerts.ts` | `UIAlertController` (`.alert`; `.actionSheet` with a popover from a bar item) | `Screens/*` (alerts in place) |
| `Shared/Toast.ts` | `UIVisualEffectView` + `UILabel`, Auto Layout, `UIAccessibility.post(.announcement)` | `Shared/Pieces.swift` (custom view) |
| `lib/skill.ts`, `lib/skills.ts` | none (DOM-free, unit-tested) | `Engine/SkillsEngine.swift` |
| `lib/skill.test.ts`, `lib/skills.test.ts` | | `Tests/EngineTests.swift` |

Phase 2 completes this table against the reference's sources (names, structure, the states it captures).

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
