# NeoCloud console

Svelte 5 + shadcn-svelte (vega preset) + Vite + Tailwind 4, built into `dist/` and embedded in the `neocloud` binary
(`build.rs` runs `bun run build` when the sources change). Components follow atomic design under
`src/lib/components/{atoms,molecules,organisms,templates}`; pages are in `src/lib/pages`, data (polling, tasks, the fake
API for stories) in `src/lib/data`. Components import nothing from `data/`; stories use `data/mocks`.

```
bun run dev               vite dev server
bun run check             svelte-check + tsc (0 errors, 0 warnings)
bun run build             dist/
bun run storybook         stories on :6020
bun run build-storybook   storybook-static/
bun run check:testids     renders every story and fails on an interactive element without a data-testid
```

## Features

`features/*.feature` describe what the console does for people, one file per requirements story
(`../requirements/stories/`), each with a link to its story. A scenario is titled in the user's words and tagged with
the acceptance criterion it checks (`@ac-4`; `@ac-022-4` for a criterion of another story it also covers); the story is
the feature's `@story-032` tag. `crates/neocloud/benchmarks/features/bench.py validate` reads those tags into the
coverage matrix. Criteria not written as features yet are still checked by `spec/neocloud/ui` (Python).

They run on [Karate v2](https://github.com/karatelabs/karate)'s UI support, the same runner, jar and launcher as
NeoCloud's API features (`../features/`, see its README): Karate drives headless Chrome over the DevTools protocol, so
there are no step definitions and no browser package in this project. Elements are found by `data-testid` only, through
`t('<id>')` from `../features/karate-config.js`. Apps are deployed through the control API
(`../features/support/deploy.feature`); `apps/*.luau` are the apps those scenarios deploy.

```
cargo build -p neocloud                                        # builds the console too (build.rs); a debug binary serves dist/ from disk
crates/neocloud/features/run.sh                                # every feature, API and console (NEOCLOUD_BIN=<path> to skip the build)
crates/neocloud/features/run.sh crates/neocloud/console/features -n "right token"   # one scenario
```

## Test ids

Every interactive element, and every element a test or story has to find or read (pages, cards, rows, dialogs, badges,
empty and error states), carries a `data-testid`. The GUI acceptance tests (`features/` here, Karate, and `spec/neocloud/ui/` for the criteria not moved yet) and
the Storybook play functions find things by id only (`getByTestId`); text is asserted, never searched for.

**Convention:** kebab-case, `<area>-<element>[-<qualifier>]`.

- `<area>` is the component or page (`environment-page`, `modules-card`, `add-module-dialog`, `releases-row`).
- A part of a component is its id plus the part: `add-module-dialog-search`, `releases-row-v1-2-0-accept`.
- A repeated element is qualified by an **identifier**: the app name, module name, release tag, revision id, node name,
  key. Never by display text, a translation, or an index. `slug()` (`src/lib/testid.ts`) makes the stable part of an
  identifier (`neocloud:kv` is `neocloud-kv`, `v1.2.0` is `v1-2-0`). An index is allowed only where the item has no
  identifier (the rows of a SQL result, a grant event, a variable not named yet).
- Ids survive copy changes and translations. State is read from attributes (`data-live`, `data-held`, `data-waiting`,
  `data-active`, `data-status`, `data-paused`, `data-healthy`, `data-tone`), not from classes or words.

| Example | Element |
| --- | --- |
| `projects-page`, `environment-page` | a page root (`PageFrame` derives `-title`, `-actions`, `-error`, `-notice`) |
| `project-card-notes`, `project-card-notes-held` | a card and a part of it |
| `module-row-neocloud-kv`, `module-row-neocloud-kv-remove` | a row and its action |
| `add-module-dialog-search`, `add-module-dialog-option-neocloud-kv` | a dialog and what it holds |
| `releases-row-v1-2-0`, `releases-row-v1-2-0-accept` | a row of the Releases table |
| `nav-build-code`, `nav-data-kv` | a sidebar item (`<group>-<item id>`) |

**In components.** Atoms and molecules take `testid` (default: their own name, e.g. `empty`, `copy-field`) and put it on
their root; the parent passes the qualified one (`<ModuleRow testid="module-row-{slug(m.module)}" />`). Parts inside are
`{testid}-<part>`. Organisms and pages set their own ids. Primitives in `components/ui` pass `data-testid` through; the
dialog's close button is `<dialog id>-close`.

**Guard.** `bun run check:testids` (needs `build-storybook` first, and Playwright's Chromium: `npx playwright-core install
chromium` or `PLAYWRIGHT_CHROMIUM=<binary>`) renders every story and lists each `button`, `a[href]`, `input`, `select`,
`textarea` and `[role=button|dialog|menuitem|switch|tab|option|radio|checkbox]` without a `data-testid`. `--dark` also
renders the dark theme; an argument filters stories by id. The ui-primitives showcase is exempt.
