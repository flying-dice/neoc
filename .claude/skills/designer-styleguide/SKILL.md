---
name: designer-styleguide
description: The designer agent's rulebook for the current Apple design language (iOS and iPadOS 26) as Framework7 9.4's iOS theme draws it, naming the Framework7 component for each job. Use when designing or reviewing a raw Framework7 prototype. It is not the vos ui-styleguide (iPadOS 16–17) and never borrows from it.
---

# Designer styleguide

The design language is Apple's current one, iOS and iPadOS 26, as Framework7 9.4's iOS theme draws it (glass capsule
bar buttons, a chevron-only back button, inset grouped lists). Nothing here comes from older iPadOS versions or from
the vos ui-styleguide; don't mix them.

The reference for how an app should feel is Apple's Notes on iPad: a sidebar of folders with counts, a middle list
grouped under large date headers, the opened note as a document, and View as / Sort By / Group By in the More menu.

Every correction a reviewer makes to a design is added here, so the same mistake is not made twice.

## Components for jobs

Use these components for these jobs, as Framework7's kitchen sink (https://framework7.io/kitchen-sink/core/?theme=ios)
shows them:

- **Top-level sections** of the app or of a screen: Framework7's tabbar (`toolbar tabbar` with icon-and-label
  `tab-link`s, https://framework7.io/docs/toolbar-tabbar). Never a segmented control.
- **Views of the same items** (list, board, gallery) are never separate tabs: see the More menu below.
- **Choosing a value in a form** (a kind, a priority, a status, a colour, a parent): a list row with the label on the
  left and the value on the right that opens Framework7's Smart Select (https://framework7.io/docs/smart-select),
  opening in a popover at regular width. Not a segmented control and not a native `<select>`.
- **A sidebar beside the content** at regular width: a left Panel with `visibleBreakpoint`, the kitchen sink's Split
  View (https://framework7.io/docs/panel), holding its own view; one screen at a time with the panel opened from the
  navbar at compact width.
- **Going up a hierarchy**: the navbar's back link. No breadcrumbs.
- **Back**: the chevron alone (`icon-back`, no text beside it).
- **Moving an item between lists**: actions (Swipeout, the item's context menu, a control on the opened item).
  Sortable only reorders within one list; build no drag and drop of your own.
- **Segmented control**: only to switch between views of the same content inside a screen, never for a form value or
  for sections.
- **A collection** reads like Notes or Mail, not a form: the navbar shows its name with the count under it
  (`Issues`, `12 Issues`); rows sit under large section headers when grouped (by status, by date); each row is the
  title in semibold, then one secondary line of key or date and a preview of the text, with a status glyph or
  thumbnail trailing (Framework7's media list); the selected row is tint-filled. No field labels, no boxed values, no
  buttons in rows.
- **A visual view** of a collection (a board's columns, a gallery) is cards previewing each item's content, with its
  title and one secondary line as a caption, under the same section headers. Cards hold no controls: an item is
  acted on by opening it or through its context menu.
- **How a collection is shown** is chosen from the navbar's More (`ellipsis_circle`) pull-down, a Framework7 popover
  menu: `View as List` / `View as Board` first, then `Select`, then `Sort By` and `Group By`, each showing its current
  choice under it.
- **Search** is a searchbar at the navbar's trailing end.
- **An opened item** (an issue, a page) reads as a document: its title as a large heading and its body text, both
  edited in place; its properties as one compact line or a short inset group of value rows (Smart Select) under the
  title. Never a stack of labelled fields. A form is only for creating something new.

When a job is not in this list, use the component the kitchen sink uses for it. If Framework7 has none, say so in the
README rather than building one.
