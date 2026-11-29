# Framework7 v8 quirks (verified against 8.3.4)

Each item was hit while building a prototype, then confirmed by reading the bundle. Grep the bundle yourself before trusting a name: `curl -L -o f7.css https://cdn.jsdelivr.net/npm/framework7@8.3.4/framework7-bundle.min.css` (and `.js`).

## Structure and init

- **The `docs/init-app` page is thin.** It shows `new Framework7({ el, name, ... })` and `app.views.create('.view-main')` and nothing on theme, dark mode or layout. Use `app-layout`, `color-themes`, `safe-areas`, `dark-mode` docs and the bundle.
- **A view is required.** Without one the page never gets `page-current`, and the iOS navbar title is not centred (the navbar size routine never runs). Use the declarative form: `<div class="view view-main view-init safe-areas">`. No router or `app.views.create` is needed for a single page.
- **The navbar needs `<div class="navbar-bg"></div>`** inside `.navbar`, before `.navbar-inner`.

## Grid

- **v8 has no `.row` / `.col`.** Markup written that way stacks every item full width (each `.button` is `display:flex` with `width:100%`). Use `grid grid-cols-N grid-gap`. Row count: `grid-rows-N` (sets `repeat(N, minmax(0,1fr))`); use it instead of hand-writing `grid-auto-rows`.
- **There are no column-span classes.** A key that spans two columns needs `grid-column: span 2` in your CSS.
- `--f7-grid-gap` is the gap variable used by `.grid-gap`.

## Dark mode

- **Dark mode is the `dark` class on `<html>`**, not `theme-dark` (a selector written for `.theme-dark` silently never matches).
- `darkMode: 'auto'` follows `prefers-color-scheme`. `app.setDarkMode(true|false)` forces a mode and removes the auto listeners. Use it for repeatable screen grabs.
- Style dark with `.dark …` selectors or by redefining your own CSS variables under `.dark`.

## Colours and buttons

- **`gray` is not a v8 colour.** Defaults are primary, red, green, blue, pink, yellow, orange, purple, deeppurple, lightblue, teal, lime, deeporange, white, black. Colour classes are generated at runtime into a `<style>` in `<head>`; `.color-gray` matches nothing and the button falls back to the primary blue.
- **Do not paint `background` on `.button-fill` with a high-specificity rule.** It beats the `.ios .button.active-state` pressed rule, so pressed feedback disappears. Use the variables instead:
  - `--f7-button-fill-bg-color`
  - `--f7-button-fill-text-color` (the `.ios` theme sets this to `#fff`, which is why key text stays white)
  - `--f7-button-fill-pressed-bg-color`
- Setting `--f7-theme-color` on a button does work, but `.ios .color-orange` (specificity 0,2,0) beats a plain `.key {}` rule, and the text colour still comes from the fill-text variable.
- **A selected/toggled look:** toggle your own class (for example `selected`) that redefines the three variables, rather than adding and removing `button-fill`.
- **`.button-round` plus a height override gives ellipses.** `.button-round` sets `--f7-button-border-radius: var(--f7-button-height)`, and `.button-large` makes that `var(--f7-button-large-height)`. If you set `--f7-button-large-height: 100%` the radius becomes `100%` and every key is an ellipse. Drop `button-round` and set `--f7-button-border-radius` yourself. For stretchy grids, rounded rectangles scale without distortion; pills do not.
- **Focus ring.** `.button { outline: 0 }`. A keyboard user gets no visible focus. Add `.yourclass.button:focus-visible { outline: 3px solid <colour>; outline-offset: 2px }` with at least 3:1 contrast in both modes.
- The `colors` app parameter cannot give iOS different light and dark colours; its dark rules only change `--f7-md-*` variables.

## Text and blocks

- **`text-color-gray` (and any `text-color-<unknown>`) does nothing**, and its `!important` rule with an undefined variable can also stop your own colour rule applying. For secondary text use `color: var(--f7-block-header-text-color)`, which follows dark mode. `text-color-red` is defined and works, but a custom contrast-checked colour is better for small text.
- **Block spacing:** use `--f7-block-padding-vertical`, `--f7-block-padding-horizontal` and `--f7-block-inset-side-margin` instead of overriding margins (a hand-written margin also overrides the `inset` margins).

## Safe areas and viewport

- **Do not overwrite `.page-content` padding.** It carries the navbar offset and `var(--f7-safe-area-bottom)`. Use `--f7-page-content-extra-padding-top` and `--f7-page-content-extra-padding-bottom`, and for the sides `padding-left: calc(16px + var(--f7-safe-area-left))` (and right). `:root` defines the safe-area variables, so a `, 0px` fallback is redundant.
- **Do not set `maximum-scale=1`** in the viewport meta. It blocks pinch zoom (WCAG 1.4.4). Use `viewport-fit=cover`.

## Icons

- **`framework7-icons` is a separate package** (`framework7-icons@5.0.5/css/framework7-icons.css`). The bundle embeds only its core icons. It is a ligature font: `<i class="f7-icons">plus</i>`. Put `aria-hidden="true"` on the `<i>`, or screen readers read the ligature text aloud, and give the button an `aria-label`. Check an icon name exists in the package before using it.

## Toast

- `app.toast.show({...})` works, but toasts carry no `role` or `aria-live`, and the default position (bottom) covers a bottom keypad. Set defaults once (`toast: { closeTimeout: 2500, position: 'top' }`), and for a failure use `const t = app.toast.create({ text, destroyOnClose: true }); t.open(); t.el?.setAttribute('role', 'alert')`.

## CSS you write around it

- **Container query units in a custom property resolve where the property is *used*,** not where it is declared (unregistered custom properties are passed down as text). So `--gap: clamp(8px, 1.6cqw, 14px)` declared on the container is fine for its children. It breaks only if the container itself uses it, or if it is registered with `@property`.
- **`container-type: size` removes content-based minimum sizing.** A flex child that should not shrink below its contents needs an explicit `min-height` (for example five 44 px keys plus gaps plus the display minimum), or the keys collapse in short windows. Make the page scroll below the minimum rather than shrink the keys.
- **Do not use `direction: rtl` to keep the end of a long line visible.** It reorders operators and punctuation. Trim leading terms in JS and prefix `… ` instead.
- **Landscape layout by aspect ratio, not `orientation`.** `(orientation: landscape) and (max-height: 500px)` gives a square window neither layout. Use `(min-aspect-ratio: 13/10) and (max-height: 520px)` and keep a minimum size.
- Size type with `rem` bounds in `clamp()` so the root font size still has an effect.

## Browser behaviour that affects testing

- **Enter on a focused `<button>` fires its click** unless the `keydown` handler calls `preventDefault()`. A global key handler that ignores Enter when a key has focus makes `2 + 3 Enter` produce `33` after a click. A typed Enter should always mean "equals"; only Space should activate the focused key.
- **Headless Chrome cannot make a window narrower than about 500 px** (`--window-size=393,852` gives `innerWidth` 500). Render the page in an iframe of the exact size inside a wrapper, centre the iframe, take the screenshot of a larger window and centre-crop. `sips -c H W in.png --out out.png` crops from the centre; `--cropOffset` did not take the top-left as expected. Playwright's `chrome-headless-shell` with `devices['iPhone 15']` is a better route if available (it also sets pixel ratio, touch and an iOS user agent).
- **Reading into an iframe over `file://`** needs `--allow-file-access-from-files`.
- **`--dump-dom` with `--virtual-time-budget`** is a simple way to run an in-page test script and read its output.
- A keyboard test that dispatches events on `document.body` misses focus-dependent bugs. Focus a real key (`el.focus()`) and dispatch on it.
