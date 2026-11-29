# Projects: UX design

This folder is the home of Projects' UX design. The design is a plain [Framework7](https://framework7.io/docs/) app:
Framework7's own sheet and script, its [app layout](https://framework7.io/docs/app-layout.html), router, pages and
components, and nothing of vos (no kit, no tokens, no shell styles, no Svelte). It runs on its own with sample data,
so every screen can be opened, tried and looked at before the app is changed to match it.

| File | What it is |
| --- | --- |
| `index.html` | The app layout: Framework7's sheet and Framework7 Icons, the app root, one main view |
| `app.js` | The screens, written as Framework7 router components (`$h`), the routes, and the app's start |
| `data.js` | The sample workspace (the app's own samples) in a Framework7 store, with the actions the screens use |
| `design.css` | Only what Framework7 has no part for: the board's columns, and page text keeping its line breaks |

## Opening it

Serve `apps/projects` (the design reads Framework7 from the app's `node_modules`) and open `/design/`:

```
cd apps/projects
python -m http.server 6020
# http://localhost:6020/design/
```

- `?theme=dark` or `?theme=light` fixes the appearance (the default follows the system).
- `?url=<route>` opens a screen. `|` chains steps: `?url=/projects/WEB/|/projects/WEB/issues/2/?from=Board`.
- A window 700 or more wide shows the projects beside the project that is open; a narrower one shows one screen at a
  time, with Back.

## The baseline

The starting point was the first Framework7 build of the app (the screens in NEOC-557):

- a hand-made split view (two Views side by side, toggled at 700 wide), outside Framework7's router;
- a project's bar with Board, Issues and Pages in a segmented control, and a trash button for deleting the project;
- an always-visible "New Issue" field across the top of every tab;
- the board as cards whose titles were tinted links, with a move button on each;
- an issue and a page drawn in place of the project, not pushed onto it: no Back transition, no swipe back.

What it got wrong:
- **Navigation:** Framework7's router wasn't used, so iPad behaviour (the list beside the detail, a pushed issue with
  Back and swipe back, a stack in a narrow window) was rebuilt by hand, and partly missing.
- **Danger:** "Delete Project" was a top-level bar button, one tap from losing a project and everything in it.
- **Clutter:** the composer field sat on every tab, whether or not you were adding anything.
- **Reading:** tinted card titles read as links in text, not as the things on the board.

## Iteration 1

- **Layout:** Framework7's [master-detail](https://framework7.io/docs/view.html#master-detail) view. The projects
  list is the master route (`/`), and a project, an issue and a page are its detail routes. On a wide window the list
  stays beside the detail. On a narrow one it's a stack with Back and swipe back. Opening an issue or a page pushes
  it onto the project.
- **The list:** a large-title page with a menu list. One row per project: icon, name, and the count of open issues.
- **A project's bar:** name with the key under it. On the right, **+** adds to the current tab (an issue, or a page)
  and **⋯** holds Delete Project, which asks in an action sheet. Board, Issues and Pages are Framework7's tab bar
  with icons at the foot of the screen (its `toolbar tabbar tabbar-icons`, with `tabs`), as on the kitchen sink.
- **Adding:** the field across the top is gone. **+** opens a form sheet (**New Issue**: its title, then Type,
  Priority and Column as segmented choices, all of which the backend already takes). Each board column ends with a
  **New Issue** row that opens the same sheet with that column chosen. Lists end with a **New Issue** or **New Page**
  row, as iOS lists do.
- **The board:** each column is an inset list of issues, with swipe actions: swipe right to move it to the next
  column, swipe left to delete.

Review of iteration 1: the board's three columns are 208px wide beside the list, and list rows don't wrap. Every
title was cut off ("Fix the foot…"). The navigation also had a bug: with `reloadDetail` on the view, every detail
replaced the last, so an issue replaced its project and Back no longer led to the board.

## Iteration 2 (the design)

- **Board cards:** issues on the board are Framework7 cards again, because a card's text wraps. The title is the
  card's header (plain text, not a tinted link) and opens the issue. The footer has the type's icon, the key, type
  and priority, and one button that moves the issue a column on (named "Move WEB-2 to In Progress" for screen
  readers). Swipe actions stay on the Issues list, where rows are full width.
- **Navigation:** only a tap in the projects list replaces the detail (`data-reload-detail` on its links). Inside a
  project, an issue or a page is pushed, so Back returns to where you were.
- **Narrow windows:** under 560 wide (or below 700, where the list leaves), the board's columns sit one under another.

### Screens

| Route | Screen | Framework7 parts |
| --- | --- | --- |
| `/` (master) | **Projects**: a large title, **+** for a new project, a menu list of projects with open counts; the project that is open is selected | `navbar-large`, `menu-list`, `item-selected` |
| `/welcome/` (detail) | **No Projects**: what a project is, and **New Project** | `block-title-large`, `block`, `button-fill` |
| `/projects/:key/` (detail) | **A project**: name and key; **+** and **⋯**; Board, Issues and Pages in the tab bar | `navbar`, `toolbar tabbar tabbar-icons toolbar-bottom`, `tab-link`, `tabs`, `tab` |
| | Board: three columns, each a count, cards, and **New Issue** | `block-title`, `badge`, `card`, `card-header`, `card-footer`, `button` |
| | Issues: every issue, with its type, key, priority and column; swipe to move or delete | `list-strong inset media-list`, `swipeout`, `list-button` |
| | Pages: each page, followed by the pages under it (saying where it is) | `list-strong inset`, `item-footer`, `list-button` |
| `/projects/:key/issues/:id/` (pushed) | **An issue**: Back (to Board or Issues), its key; its title to type over; Status, Type and Priority as choices in a popover; its description; when it changed; **⋯** for Delete Issue | `item-input`, `smart-select` (`data-open-in="popover"`), `textarea.resizable`, `block-footer` |
| `/projects/:key/pages/:id/` (pushed) | **A page**: Back (to the page above, or Pages); where it is; its title; when it changed; its text; the pages under it, and **New Page Under It**; **Edit** and **⋯** for Delete Page | `block-header`, `block-title-large`, `block`, `list` |
| `/new-project/` (sheet) | **New Project**: Cancel, Add; Name and Key; the key's example, or why it is refused | routable `popup`, `item-input`, `item-input-invalid`, `block-footer` |
| `/projects/:key/new-issue/` (sheet) | **New Issue**: its title; Type, Priority, Column | routable `popup`, `segmented-strong segmented-round` |
| `/projects/:key/new-page/` (sheet) | **New Page**, or **New Page Under It** | routable `popup` |
| `/projects/:key/pages/:id/edit/` (sheet) | **Edit Page**: Cancel, Done; title and text | routable `popup`, `textarea.resizable` |

### Rules the screens keep

- **Losing something always asks first.** Deleting asks in an action sheet, which on a wide window is a popover over
  the button that asked. Cancelling a sheet with something typed asks "You have unsaved changes." with Discard
  Changes and Keep Editing. Escape closes a sheet or an action sheet.
- **One way in for everything, plus shortcuts.**
  - An issue's column is always its Status in the issue. The card's move button and swiping are quicker ways to the
    same thing.
  - Adding is always **+** in the bar. The rows at the ends of columns and lists are shortcuts to it.
- **Framework7 as it comes.** Its colours, type, radii, glass bars, sheets and popovers aren't restyled. The two
  exceptions are in `design.css`: the board's columns and page text keeping its line breaks. Icons at a size other
  than Framework7's default use an inline `font-size`, as Framework7's own Icon `size` does.

## Realising it in the app

The app (`apps/projects/src`) is drawn with Framework7's Svelte components, so the design maps over one-to-one:

- the routes above become the app's routes, with Svelte route components and `master: true` / `detailRoutes` on a
  `View` with `masterDetailBreakpoint={700}`;
- the sheets become routable popups, and the action sheets Framework7's `actions`;
- the app's state (`src/lib/projects.svelte.ts`) stays the single source; screens read it, and its calls go to the
  backend as now.

The hand-made split view, the composer bar and the top-level delete buttons go.
