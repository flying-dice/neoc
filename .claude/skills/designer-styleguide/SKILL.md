---
name: designer-styleguide
description: Apple's current design language (iPadOS 26, Liquid Glass) for building apps with Framework7 ONLY. The rulebook naming the Framework7 component for each job, plus Apple's Human Interface Guidelines for iPadOS 26 as references. Use only when building or reviewing a Framework7 app; never for vos UI built on the kit (that is the ui-styleguide, iPadOS 16–17), and never mix the two.
---

# Designer styleguide

> **For use ONLY when building apps with Framework7.** It describes Apple's current design language (iPadOS 26) as
> Framework7 draws it. Don't apply it to anything else, and don't apply anything else to a Framework7 app.

The design language is Apple's current one, iOS and iPadOS 26, as Framework7 9.4's iOS theme draws it (glass capsule
bar buttons, a chevron-only back button, inset grouped lists). Nothing here comes from older iPadOS versions or from
the vos ui-styleguide; don't mix them.

The reference for how an app should feel is Apple's Notes on iPad: a sidebar of folders with counts, a list grouped
under large date headers, the opened note as a document, and View as / Sort By / Group By in the More menu. Notes is the
reference for structure and behaviour only. The look is Framework7's out of the box: never set colours, backgrounds,
widths or sizes to make it look more like Notes, and write no CSS to move a Framework7 part somewhere it doesn't go.

Every correction a reviewer makes to a design is added here, so the same mistake is not made twice.

A reference app or screenshot (a native app to clone, Notes) sets the screens, their content, order, wording, flows and
behaviour. Which component draws each control always comes from this styleguide, even when the reference draws it
differently: a reference's segmented control for sections is still a tab bar here.

## Components for jobs

**Only what the kitchen sink shows.** Every component appears exactly as a kitchen sink page shows it: the same
markup, the same classes, in the same kind of container. Never put one component inside another unless a kitchen sink
page does (a segmented control inside an inset block or a list row, a card inside a list, a list inside a card), never
leave off a class the kitchen sink uses, and never compose your own control out of Framework7 parts. If a reference
app draws something Framework7's kitchen sink has no example of, use the nearest kitchen sink pattern as it stands and
say so in the README. Before using a component, open its kitchen sink page and copy its markup.

Use these components for these jobs, as Framework7's kitchen sink (https://framework7.io/kitchen-sink/core/?theme=ios)
shows them:

- **Top-level sections** of the app or of a screen: Framework7's tabbar (`toolbar tabbar` with icon-and-label
  `tab-link`s, https://framework7.io/docs/toolbar-tabbar). Never a segmented control. On iPad (regular width) the tab
  bar sits near the top of the window (`toolbar-top`), as iPadOS 26 draws it; at compact width it floats at the
  bottom ([Tab bars](references/hig/tab-bars.md)).
- **Views of the same items** (list, board, gallery) are never separate tabs: see the More menu below.
- **Choosing a value in a form** (a kind, a priority, a status, a colour, a parent): a list row with the label on the
  left and the value on the right that opens Framework7's Smart Select (https://framework7.io/docs/smart-select),
  opening in a popover at regular width. Not a segmented control and not a native `<select>`.
- **A sidebar beside the content** at regular width: a left Panel with `visibleBreakpoint`, the kitchen sink's Split
  View (https://framework7.io/docs/panel), holding its own view; one screen at a time with the panel opened from the
  navbar at compact width. Two columns only, sidebar and content: a list opens its item by pushing it in the content
  view, never in a third column.
- **The sidebar's bar** is a stock navbar with the sidebar's name as its title and its buttons in `right`; nothing
  squeezed in beside the title.
- **A tab bar belongs to the view it switches**: it sits inside that view (in the content view, under or over its
  pages), never floating over a different column.
- **Going up a hierarchy**: the navbar's back link. No breadcrumbs.
- **Back**: the chevron alone (`icon-back`, no text beside it).
- **Moving an item between lists**: actions (Swipeout, the item's context menu, a control on the opened item).
  Sortable only reorders within one list; build no drag and drop of your own.
- **Segmented control**: only to switch between views of the same content inside a screen, never for a form value or
  for sections. When one is used it is always `segmented segmented-strong segmented-round`: iOS draws the track
  and the selected segment as capsules, and without `segmented-round` Framework7 gives them the button's square-ish
  8 px corners.
- **A collection** reads like Notes or Mail, not a form: the navbar shows its name with the count under it
  (`Issues`, `12 Issues`); rows sit under large section headers when grouped (by status, by date); each row is the
  title in semibold, then one secondary line of key or date and a preview of the text, with a status glyph or
  thumbnail trailing (Framework7's media list); the selected row is tint-filled. No field labels, no boxed values, no
  buttons in rows, and nothing trailing that looks like a control (an empty circle reads as a radio button): state is
  words in the secondary line or a stock `badge`.
- **A visual view** of a collection (a board's columns, a gallery) is cards previewing each item's content, with its
  title and one secondary line as a caption, under the same section headers. Cards hold no controls: an item is
  acted on by opening it or through its context menu.
- **How a collection is shown** is chosen from the navbar's More (`ellipsis_circle`) pull-down, a Framework7 popover
  menu: `View as List` / `View as Board` first, then `Select`, then `Sort By` and `Group By`, each showing its current
  choice under it.
- **Search** is a searchbar at the navbar's trailing end.
- **Navbar and toolbar items** are plain `link`s (an icon, or a word such as `Done`), exactly as the kitchen sink's
  navbars hold them, and nothing else: no `button` of any kind, no badge, chip, status capsule, avatar or label in a
  navbar's `left` or `right`. Anything there sits on Framework7's glass group and becomes a surface on a surface. An
  on/off state is the link's icon (filled when on); an item's status is shown in the page, not in its bar.
- **No glass capsule behind bar items.** Framework7 9.4's iOS theme draws each navbar and toolbar `left`, `right` and
  pane as an imitation glass capsule. That is the one Framework7 look you remove, with exactly this rule in `app.css`
  and nothing more:

  ```css
  /* The reviewer's decision: bar items sit on the bar, with no imitation glass capsule behind them. */
  .ios .navbar .left, .ios .navbar .right, .ios .navbar .navbar-pane,
  .ios .toolbar .left, .ios .toolbar .right, .ios .toolbar-pane {
    background-color: transparent;
    box-shadow: none;
    backdrop-filter: none;
  }
  ```
- **An opened item** (an issue, a page) reads as a document: the navbar title is the item's name (not its key), then its
  body text straight under the title, both edited in place. Its properties come after the text, or behind the navbar's
  More button, as Smart Select rows; they never sit between the title and the text. Never a stack of labelled fields.
  A form is only for creating something new.

When a job is not in this list, use the component the kitchen sink uses for it. If Framework7 has none, say so in the
README rather than building one.

## Checking the look

Before reporting done, put a screenshot of each screen at 1366×1024 beside the matching Notes reference and the
kitchen sink page for its components. Fix what differs in structure (what is where, what is primary, what reads as a
control). Differences of colour or size that come from Framework7's own look are expected; leave them.

## Apple's Human Interface Guidelines (iPadOS 26)

Apple's own pages, converted from developer.apple.com on 2026-11-29, with only the iOS and iPadOS platform notes kept.
Where a rule above and a page below disagree, the rule above wins (it records a reviewer's decision); otherwise the
pages are binding. Read the pages for the components a design uses.

| Page | What it covers |
| --- | --- |
| [Accessibility](references/hig/accessibility.md) | Accessible user interfaces empower everyone to have a great experience with your app or game. |
| [Action sheets](references/hig/action-sheets.md) | An action sheet is a modal view that presents choices related to an action people initiate. |
| [Alerts](references/hig/alerts.md) | An alert gives people critical information they need right away. |
| [Buttons](references/hig/buttons.md) | A button initiates an instantaneous action. |
| [Collections](references/hig/collections.md) | A collection manages an ordered set of content and presents it in a customizable and highly visual layout. |
| [Color](references/hig/color.md) | Judicious use of color can enhance communication, evoke your brand, provide visual continuity, communicate status and feedback, and help people understand information. |
| [Context menus](references/hig/context-menus.md) | A context menu provides access to functionality that’s directly related to an item, without cluttering the interface. |
| [Dark Mode](references/hig/dark-mode.md) | Dark Mode is a systemwide appearance setting that uses a dark color palette to provide a comfortable viewing experience tailored for low-light environments. |
| [Designing for iPadOS](references/hig/designing-for-ipados.md) | People value the power, mobility, and flexibility of iPad as they enjoy media, play games, perform detailed productivity tasks, and bring their creations to life. |
| [Disclosure controls](references/hig/disclosure-controls.md) | Disclosure controls reveal and hide information and functionality related to specific controls or views. |
| [Drag and drop](references/hig/drag-and-drop.md) | Using drag and drop, people can move or duplicate selected photos, text, and other content by dragging the selection from one location to another. |
| [Edit menus](references/hig/edit-menus.md) | An edit menu lets people make changes to selected content in the current view, in addition to offering related commands like Copy, Select, Translate, and Look Up. |
| [Feedback](references/hig/feedback.md) | Feedback helps people know what’s happening, discover what they can do next, understand the results of actions, and avoid mistakes. |
| [Icons](references/hig/icons.md) | An effective icon is a graphic asset that expresses a single concept in ways people instantly understand. |
| [Keyboards](references/hig/keyboards.md) | A physical keyboard can be an essential input device for entering text, playing games, controlling apps, and more. |
| [Labels](references/hig/labels.md) | A label is a static piece of text that people can read and often copy, but not edit. |
| [Layout](references/hig/layout.md) | A consistent layout that adapts across display sizes, orientations, and multitasking configurations helps people understand and enjoy your app or game on all their devices. |
| [Lists and tables](references/hig/lists-and-tables.md) | Lists and tables present data in one or more columns of rows. |
| [Loading](references/hig/loading.md) | The best content-loading experience finishes before people become aware of it. |
| [Materials](references/hig/materials.md) | A material is a visual effect that creates a sense of depth, layering, and hierarchy between foreground and background elements. |
| [Menus](references/hig/menus.md) | A menu reveals its options when people interact with it, making it a space-efficient way to present commands in your app or game. |
| [Modality](references/hig/modality.md) | Modality is a design technique that presents content in a separate, dedicated mode that prevents interaction with the parent view and requires an explicit action to dismiss. |
| [Multitasking](references/hig/multitasking.md) | Multitasking lets people switch quickly from one app to another, performing tasks in each. |
| [Pickers](references/hig/pickers.md) | A picker displays one or more scrollable lists of distinct values that people can choose from. |
| [Pointing devices](references/hig/pointing-devices.md) | People can use a pointing device like a trackpad or mouse to navigate the interface and initiate actions. |
| [Pop-up buttons](references/hig/pop-up-buttons.md) | A pop-up button displays a menu of mutually exclusive options. |
| [Popovers](references/hig/popovers.md) | A popover is a transient view that appears above other content when people click or tap a control or interactive area. |
| [Pull-down buttons](references/hig/pull-down-buttons.md) | A pull-down button displays a menu of items or actions that directly relate to the button’s purpose. |
| [Search fields](references/hig/search-fields.md) | A search field lets people search a collection of content for specific terms they enter. |
| [Searching](references/hig/searching.md) | People use various search techniques to find content on their device, within an app, and within a document or file. |
| [Segmented controls](references/hig/segmented-controls.md) | A segmented control is a linear set of two or more segments, each of which functions as a button. |
| [Selection and input](references/hig/selection-and-input.md) |  |
| [SF Symbols](references/hig/sf-symbols.md) | SF Symbols provides thousands of consistent, highly configurable symbols that integrate seamlessly with the San Francisco system font, automatically aligning with text in all weights and sizes. |
| [Sheets](references/hig/sheets.md) | A sheet helps people perform a scoped task that’s closely related to their current context. |
| [Sidebars](references/hig/sidebars.md) | A sidebar appears on the leading side of a view and lets people navigate between areas of your app or top-level collections of content, like folders and playlists. |
| [Split views](references/hig/split-views.md) | A split view manages the presentation of multiple adjacent panes of content, each of which can contain a variety of components, including tables, collections, images, and custom views. |
| [Tab bars](references/hig/tab-bars.md) | A tab bar lets people navigate between top-level sections of your app. |
| [Text fields](references/hig/text-fields.md) | A text field is a rectangular area in which people enter or edit small, specific pieces of text. |
| [Text views](references/hig/text-views.md) | A text view displays multiline, styled text content, which can optionally be editable. |
| [Toggles](references/hig/toggles.md) | A toggle lets people choose between a pair of opposing states, like on and off, using a different appearance to indicate each state. |
| [Toolbars](references/hig/toolbars.md) | A toolbar provides convenient access to frequently used commands, controls, navigation, and search. |
| [Typography](references/hig/typography.md) | Your typographic choices can help you display legible text, convey an information hierarchy, communicate important content, and express your brand or style. |
| [Undo and redo](references/hig/undo-and-redo.md) | Undo and redo gives people easy ways to reverse many types of actions, which can also help people explore and experiment safely as they learn a new interface or task. |
| [Windows](references/hig/windows.md) | A window presents UI views and components in your app or game. |
| [Writing](references/hig/writing.md) | The words you choose within your app are an essential part of its user experience. |
