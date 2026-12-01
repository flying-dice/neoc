---
type: design
---

# Agents window

Design handover for the Agents window. The working prototype is [prototype/Agents.swift](../prototype/Agents.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`, through the swift-prototypes `capture.sh`); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Agents --selftest`, 175 checks, all passing) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer's reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; rule IDs are cited as `NAV-05`, `LIST-03`…. Its colours are the tokens in `tokens.css`, written out in the Swift.
2. The vault's stories, decisions and index, which came from a brief about the current app. The design was made from those, not from the shipped app's code or screens.
3. Apple's guidance, fetched with Sosumi: [Split views](https://developer.apple.com/design/human-interface-guidelines/split-views) (persistently highlight the selection; account for narrow, compact and intermediate widths) and [Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets) (prefer form sheets on iPad; Cancel leading, confirming action trailing; an action sheet for unsaved changes; one sheet at a time).
4. The [Skills](../../../skills/requirements/designs/002-skills-window.md) vault, whose prototype supplied the shared parts (tokens, navigation bar, grouped sections, alerts, action sheet) and the structure of this page. The Notes and Terminal vaults were not on this branch to compare with.

Where the repo departs from Apple on purpose (pre-Liquid Glass look, accessible red and blue), the repo wins.

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering, a real agent or a real stream. **Live-window input was not tested:** the window was never opened and no key or pointer event was sent. The prototype is a macOS app: text is set at the ramp's point sizes in the system font (the vos font, Inter, is not used). In `--render`, text fields and scroll views are static stand-ins because `ImageRenderer` cannot draw AppKit controls (menus show only their label), so images show layout, not live editing; the popover menu, details popover, sheets and dialogs are hand-drawn so they render. A transcript is shown scrolled to its newest end, with the older items fading out at the top. All data is invented: no agent is contacted, and the tokens, addresses and keychain names are fake. "Working…" is a state, not a connection. Treat this as a well-checked proposal.

## Discover

**Objective** (from the [index](../index.md)): start a conversation with any agent in one step, follow what it is doing, and stay in control of what it may do.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening Agents | See their agents and recent chats at once | [Browse agents and chats](../stories/001-browse-agents-and-chats.md) |
| Someone adding an agent | Say where it runs, then fill in only what applies | [Add an agent](../stories/002-add-an-agent.md), [remote](../stories/003-connect-a-remote-agent.md), [container](../stories/004-run-an-agent-in-a-container.md), [program](../stories/005-run-a-program-on-this-machine.md) |
| Someone maintaining agents | Change or remove one, knowing the consequences | [Edit](../stories/006-edit-an-agent.md), [Remove](../stories/007-remove-an-agent.md), [Keep or discard](../stories/008-keep-or-discard-form-changes.md) |
| Someone about to talk | Start with one tap and write | [Start a chat](../stories/009-start-a-chat.md), [Send a message](../stories/010-send-a-message-and-follow-the-reply.md) |
| Someone watching an agent work | Answer its questions, stop it, come back later | [Permission request](../stories/011-answer-a-permission-request.md), [Stop](../stories/012-stop-the-agent.md), [Come back](../stories/013-come-back-to-a-chat.md) |
| Someone tidying | Delete a chat knowing what goes | [Delete a chat](../stories/014-delete-a-chat.md) |
| Someone setting an agent up | Give it secrets, tools and skills safely | [Environment and MCP](../stories/015-give-an-agent-secrets-and-tools.md), [Skills](../stories/016-give-a-container-agent-skills.md) |
| Someone with Docker stopped | Keep using other agents | [Docker down](../stories/017-use-agents-when-docker-is-down.md) |
| Anyone hit by a failure | See why and not lose their text | [Recover from a failure](../stories/018-recover-from-a-failure.md) |

**Context:** a VOS window from 360×420 up, light and dark, pointer, touch and keyboard. A conversation is long and read from the bottom; forms are long and rarely used.

## Define

Principles (Judgement):

1. One step from opening the window to writing: the agent row is the start button ([decision](../decisions/011-a-tap-starts-a-chat-an-info-button-edits.md)).
2. The conversation is the product: its text leads, and the machinery (tool calls) is quiet ([decision](../decisions/010-consecutive-tool-calls-collapse-into-one-row.md)).
3. A question from the agent is answered where it was asked ([decision](../decisions/009-permission-requests-are-answered-in-the-conversation.md)).
4. A form shows only the fields of its type, and an error is one sentence under the section it is about ([decision](../decisions/007-check-the-form-as-you-go-and-the-world-on-save.md)).
5. Say what a removal or deletion takes with it, by kind ([decision](../decisions/008-removal-says-what-it-takes-with-it.md)).
6. A secret is never shown back ([decision](../decisions/006-secrets-stay-in-the-keychain.md)).
7. Fewer panes at narrower widths, never fewer functions (`LAYOUT-11`).

| Criterion | Tied to | Result |
| --- | --- | --- |
| Browse: order, subtitles, initials, times, 200 cap, orphaned agent name | Story 001 | **Measured**, 8 checks |
| Add: type first, required fields per type, name limit, picture types | Story 002 | **Measured**, 8 |
| Remote: schemes, credentials, host, limits, token behaviour | Story 003 | **Measured**, 15 |
| Container and program: defaults, relative folder, missing folder at Save | Stories 004, 005 | **Measured**, 8 |
| Edit, remove (including a removed agent's chat), discard | Stories 006, 007, 008 | **Measured**, 17 |
| Start and send: blank chat, title rules, ordering, tool grouping, drafts, one message at a time, timeout note | Stories 009, 010 | **Measured**, 19 |
| Permission by request, waiting counts as working, Stop, fresh-session note | Stories 011, 012, 013 | **Measured**, 11 |
| Delete chat, two questions, mid-turn | Story 014 | **Measured**, 7 |
| Environment, MCP, skills | Stories 015, 016 | **Measured**, 10 |
| Docker down, failure | Stories 017, 018 | **Measured**, 7 |
| Long content: the rule for each kind (prose wraps, names and titles cut at the end, paths, addresses and tool rows cut in the middle, code, tables and a request's command scroll inside their box, a field scrolls its own text); a reply with a code block and a table has one of each and both scroll; a wide line needs to scroll at 360; the fixtures sit at the limits; the usual state has none of it | Stories 001, 002, 003, 004, 009, 010, 011, 015; the no-sideways-overflow NFR; [decision 013](../decisions/013-long-content-stays-inside-its-box.md) | **Measured**, 15 checks on the rules, the fixtures, the composer's placeholder and the scroll test; how SwiftUI wraps and cuts text **by image** only |
| Text ≥ 4.5:1 on its real surface, both appearances; initials ≥ 4.5:1 on each of nine colours | `COLOR-14/16`, accessibility NFR | **Measured**, 50 (tables below) |
| Row height ≥ 44 (agent and chat rows min 44 with 10 pt vertical padding, so 58 with the 36 pt avatar; info button 44×44; type-picker and MCP rows 44; bar items 44), inset 16, bar 50 with its content centred | `LAYOUT-03/04/14` | **Measured by image** |
| Every control reachable by keyboard; announcements; the real wait for a silent agent; streaming itself; a link opening outside the app; a send failure other than Docker; a loading state | Accessibility and reliability NFRs | **Not tested or not designed** |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | A list and a chat in a stack; sidebar of agents, then chats, then chat (three columns); agents and chats together, then the chat | Built the third. Agents and chats are both ways into a conversation; two lists in one column keep the chat wide ([decision](../decisions/005-two-columns-that-collapse-to-a-stack.md)). The first two were only reasoned. The first build drew the sidebar as inset-grouped cards, which the review found against `NAV-05`; it is now a sidebar list with pills (**Reviewed**). | Sidebar of agents and chats, then the chat |
| Row meaning | Tap edits and a button chats; tap chats and ⓘ opens the form; tap chats and ⓘ shows details with Edit inside | The most common act should be the whole row ([decision](../decisions/011-a-tap-starts-a-chat-an-info-button-edits.md)). The second was built first and the review found it against `LIST-08` (an info button only informs); the third was then built (**Reviewed**). | Tap starts a chat; ⓘ shows a details popover with Edit Agent… |
| Type choice | A segmented control at the top of one long form; a first sheet of three rows with descriptions | The long form would show most fields empty. The picker was built, with the explanation under each type and a note that it cannot be changed. Only the picker was built. | Picker sheet, then the form |
| Form | A pushed screen; a form sheet with grouped sections | Apple: prefer form sheets on iPad ([Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets)); the form is a short task done rarely. | Form sheet, top-anchored below 700 |
| Secrets | Show masked dots; show nothing | Masked dots reveal length and that something is set; "Unchanged" and "None" say what the person needs. | "Unchanged" / "None" and Remove Token |
| Environment rows | A pushed list; inline rows with a typed/keychain choice | Built inline: name, then value or key glyph with service and account, minus button, Add Variable menu. The live window's text fields were not driven. | Inline rows |
| Permission request | A modal alert; a card in the transcript | A modal hides the conversation that led to it ([decision](../decisions/009-permission-requests-are-answered-in-the-conversation.md)). The card was built; its first version had two filled buttons, which the review found against `CTRL-02`. | Card, the agent's own options in order: the first allowing option filled, other allowing options grey, a refusal plain |
| Tool calls | One row each; collapsed runs | A busy turn of 12 calls would bury the text ([decision](../decisions/010-consecutive-tool-calls-collapse-into-one-row.md)). Built collapsed. | One quiet row per run |
| Your message | A plain line; a bubble | A tinted bubble separates the person from the agent's unframed text at a glance; white on the tint fill is 5.57:1 light and 5.31:1 dark (**Measured**). | Bubble, trailing, text selectable |
| Secondary permission buttons | Tint text on the grey fill; label text | Tint on the dark grey fill measured 3.77:1 and failed the 4.5:1 check (**Measured**, fixed). | Label colour: 18.21:1 light, 10.69:1 dark |
| Discard | One dialog; action sheet narrow, popover wide | Same as the other vaults (`MODAL-14/15`): a popover under Cancel, no Cancel button. | Action sheet / popover |
| Delete and remove | An action sheet; an alert | Destructive confirmation is an alert (`MODAL-12`); a second alert asks about background work. | Alerts |
| Docker down | A banner above the chat; a panel in place of the transcript; a panel in place of the composer | The transcript can still be read, so only the composer is replaced (**Reviewed**: the first build hid the transcript). | Panel with field and Try Again in place of the composer |
| Long content | Let the content set the width and let the page scale; cut everything with an ellipsis; wrap, cut or scroll by kind | The Skills page's first phone build let one long URL widen the page about five times over. In this prototype the first code box let its text set the width and every paragraph widened with it (**Measured by image**, fixed). Cutting a command hides what the person is asked to allow; wrapping a code line or a table row changes what it says. | Wrap prose, cut names, titles and paths, scroll code, tables and commands inside their box ([decision](../decisions/013-long-content-stays-inside-its-box.md)) |
| Title of a blank chat | An empty header; "New chat" | The title says what the chat is before it exists ([decision](../decisions/004-the-first-line-names-the-chat.md)). | "New chat" |

## The design

<img src="images/agents-window-light.png" width="720" alt="Agents at 980 by 680, light: the sidebar with three agents, Add Agent and four chats, and a chat open with the agent's reply, a changed file and a permission request with Allow Once, Always Allow and Refuse">
<img src="images/agents-window-dark.png" width="720" alt="The same window, dark">

<img src="images/agents-window-thoughts-light.png" width="520" alt="The start of the open chat: Show Earlier Messages, the person's message as a bubble, a thought, a plan with done, in progress and to do steps, then a collapsed row of three tools">
<img src="images/agents-window-streaming-dark.png" width="520" alt="A chat while the agent works, dark: the reply so far, Working…, and a Stop button in the composer">
<img src="images/agents-window-info-light.png" width="520" alt="The details popover of the Claude Code row, light: type, image, work folder, number of chats and Edit Agent…">
<img src="images/agents-window-stopped-light.png" width="520" alt="After Stop, light: the waiting request reads Stopped before you answered and a note says You stopped the agent">
<img src="images/agents-window-orphan-dark.png" width="520" alt="A chat whose agent was removed, dark: the strip says Removed agent and a sentence replaces the composer">
<img src="images/agents-window-blank-light.png" width="520" alt="A new chat with Build Bot, light: the agent row is highlighted, the title reads New chat and the detail invites the first message">
<img src="images/agents-window-empty-light.png" width="520" alt="No agents and no chats: No Chat Open explains the three kinds and offers Add Agent">
<img src="images/agents-window-nochats-dark.png" width="520" alt="Agents but no chats, dark: No Chats in the sidebar and No Chat Open asks to pick an agent">

<img src="images/agents-window-form-container-light.png" width="520" alt="New Container Agent form sheet, light: name and picture, image with a chooser, command, environment rows with a keychain item, work folder and skills">
<img src="images/agents-window-form-error-dark.png" width="520" alt="New Remote Agent with an address that carries a user name and password, dark: the address is red, one sentence under Connection says what to do, and Save is unavailable">
<img src="images/agents-window-discard-dark.png" width="520" alt="Edit Agent with a changed name, dark: the discard popover is anchored under Cancel">
<img src="images/agents-window-timeout-dark.png" width="520" alt="A note that the agent did not answer in time, dark, with the message still in the transcript">
<img src="images/agents-window-delete-chat-light.png" width="520" alt="The Delete this chat alert over a remote agent's chat, light">
<img src="images/agents-window-dockerdown-dark.png" width="520" alt="A container agent's chat with Docker stopped, dark: the transcript stays and the Docker Isn't Running panel with a field for another address and Try Again replaces the composer">

<img src="images/agents-iphone-list-light.png" width="200" alt="iPhone: the sidebar as the first screen of a stack, with chevrons on chats">
<img src="images/agents-iphone-light.png" width="200" alt="iPhone: the chat, with a back button named Agents">
<img src="images/agents-iphone-add-light.png" width="200" alt="iPhone: the Add Agent sheet with Remote, Container and Program">
<img src="images/agents-iphone-form-remote-dark.png" width="200" alt="iPhone: the remote form, dark">
<img src="images/agents-iphone-form-program-light.png" width="200" alt="iPhone: the program form, light">
<img src="images/agents-iphone-edit-remote-light.png" width="200" alt="iPhone: editing a remote agent, light: Token shows Unchanged and Remove Token is red">
<img src="images/agents-iphone-discard-light.png" width="200" alt="iPhone: the discard action sheet with Discard Changes in red and Keep Editing apart">
<img src="images/agents-iphone-menu-dark.png" width="200" alt="iPhone: the chat's menu, Edit Agent and Delete Chat in red, dark">
<img src="images/agents-iphone-stop-bg-light.png" width="200" alt="iPhone: the Stop the work in the background alert, light">
<img src="images/agents-iphone-remove-agent-dark.png" width="200" alt="iPhone: the Remove Claude Code alert over the edit form, dark">
<img src="images/agents-iphone-loadfail-light.png" width="200" alt="iPhone: a load failure banner with Retry">
<img src="images/agents-iphone-blank-send-dark.png" width="200" alt="iPhone: Write something first. above the composer, dark">

<img src="images/agents-min-light.png" width="200" alt="Minimum 360 by 420: the chat with Back as its back button">
<img src="images/agents-below-min-light.png" width="200" alt="Below the minimum, 320 by 480: the chat still holds together">
<img src="images/agents-below-min-form-dark.png" width="200" alt="Below the minimum, 320 by 480, dark: the remote form with an error">
<img src="images/agents-min-form-error-light.png" width="200" alt="Minimum: the remote form with an error, Choose… on one line">
<img src="images/agents-ipad-mini-light.png" width="260" alt="iPad mini portrait, light: sidebar and chat side by side">
<img src="images/agents-iphone-landscape-dark.png" width="420" alt="iPhone landscape, dark: two columns at 852 wide">

<img src="images/agents-iphone-longcontent-light.png" width="200" alt="iPhone, long content, light: a chat whose agent has an 80-character name; the title is cut at the end, the agent strip is cut, a changed file and a tool row are cut in the middle, a request's long command scrolls inside its box, and the composer reads Message the agent">
<img src="images/agents-iphone-longcontent-dark.png" width="200" alt="The same, dark">
<img src="images/agents-iphone-longcontent-code-light.png" width="200" alt="iPhone, long content, light: a thought and a reply whose long URL and unbroken word wrap anywhere, a code block and a table that scroll sideways inside their own box with a scroll indicator, a bullet with a long URL, and a tool row whose first tool is cut in the middle while 'and 1 more' stays">
<img src="images/agents-iphone-longcontent-code-dark.png" width="200" alt="The same, dark">
<img src="images/agents-iphone-longcontent-list-light.png" width="200" alt="iPhone, long content: the sidebar with an agent whose name is cut at the end, one whose address is cut in the middle, and a chat whose title is cut at the end">
<img src="images/agents-iphone-longcontent-form-light.png" width="200" alt="iPhone, long content: the long container agent's form, each field one line cut in the middle in the static render (a field scrolls its own text), environment rows with a long name and value and a keychain item with a long service">
<img src="images/agents-min-longcontent-light.png" width="200" alt="Minimum 360 by 420, long content: the end of the chat, the request's command scrolling inside its box">
<img src="images/agents-min-longcontent-code-light.png" width="200" alt="Minimum 360 by 420, long content: a code block and a table scrolling inside their box, a long URL wrapping in a bullet">
<img src="images/agents-min-longcontent-list-light.png" width="200" alt="Minimum 360 by 420, long content: the sidebar with long names cut">
<img src="images/agents-min-longcontent-form-light.png" width="200" alt="Minimum 360 by 420, long content: the long container agent's form">
<img src="images/agents-window-longcontent-light.png" width="520" alt="980 by 680, long content: the long chat open beside the sidebar">
<img src="images/agents-window-longcontent-code-light.png" width="520" alt="980 by 680, long content: the reply with a code block and a table scrolling inside their boxes">
<img src="images/agents-window-longcontent-form-light.png" width="520" alt="980 by 680, long content: the long container agent's form sheet">

More states, each in light and dark (replace `light` with `dark`): [delete a container agent's chat](images/agents-iphone-delete-container-chat-light.png), [container form with Docker down](images/agents-iphone-dockerdown-form-light.png), [container form, phone](images/agents-iphone-form-container-light.png), [remote form error on a wide window](images/agents-window-form-error-light.png), [empty list, phone](images/agents-iphone-empty-light.png), [no chats, phone](images/agents-iphone-nochats-light.png), [streaming, phone](images/agents-iphone-streaming-light.png), [blank chat, phone](images/agents-iphone-blank-light.png), [Docker down chat, phone](images/agents-iphone-dockerdown-light.png), [the minimum for every state](images/agents-min-discard-light.png), [iPad 11 inch](images/agents-ipad-11-light.png).

**Screens.**

- **Sidebar** (`NAV-05`, `LIST-08`): Large Title "Agents". Agent rows (minimum 44, 10 pt vertical padding, a 2 pt line gap) with a 36 pt avatar (picture or initials on a colour), the name, a subtitle (address, "Container" or the command) and an ⓘ button that opens a details popover with Edit Agent…, then Add Agent…. A Chats group headed in Headline, newest first, each a chat glyph, a title, the agent's name, a gear when the agent holds background work, and the age; the open chat, or the agent of a blank chat, is a tint pill (`NAV-02`).
- **Chat** (detail): the chat's title in the bar, a menu (Edit Agent…, Delete Chat); a strip naming the agent and its kind; the transcript; the composer. A blank chat shows an invitation instead of the transcript. Your messages are tint bubbles trailing; the agent's text is Markdown without a frame; thoughts are small secondary text; a plan is a card with a state glyph per step; a file change is a row with the path, lines added and removed, and a chevron; tools are one quiet row; a permission request is a card.
- **Type picker, form** (sheets): Cancel leading and Save trailing in semibold, 540 pt wide at most, top-anchored below 700. Sections: name and picture; the type's own (Connection, Container, Program); Environment; Workspace; Skills; MCP servers; and, when editing, a red Remove Agent row.
- **Long content** (`--keys longcontent`, [decision 013](../decisions/013-long-content-stays-inside-its-box.md)): prose wraps anywhere, a name or title is cut at the end, a path, an address, an image name and a tool row are cut in the middle, a code block, a table and a request's command scroll sideways inside their box (a static clipped box with a scroll indicator in the renders), and a field keeps its value whole. The transcript and composer are on the white ground and the sidebar and forms on the grey.
- **Alerts, action sheet, menu:** as in Develop.
- **Panels:** Docker down, No Chat Open, No Chats and the load banner.

**Never changes:** a 50 pt bar with an inline Headline title (`NAV-07`), plain tint bar items (`NAV-10`), Cancel leading and the confirming action trailing (`NAV-11`), 44 pt or taller rows with 16 pt insets, one-sentence errors as section footers, destructive items red and last, the composer at the bottom with a 44 pt send or Stop button.

**Flexes:** the sidebar's width (280 to 340 from 700 up, `min(340, max(280, w × 0.34))`: a deliberate departure from the shared 200 to 280 column, see Known limits); below 700 the columns become a stack with a back button, falling back to "Back" when the title would not fit (`NAV-09`); sheets narrow to the window less 32 and anchor to the top.

**Colours** (**Measured**, composited over the real surface):

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on grouped / on elevated | 18.82 / 21.00 | 17.01 / 17.01 |
| Secondary label on grouped / on row / on elevated | 4.85 / 5.16 / 5.16 | 5.95 / 5.27 / 5.95 |
| Secondary label on the composer field | 4.89 | 5.26 |
| Tint text on grouped / on row | 4.99 / 5.57 | 6.01 / 4.92 |
| Red text on grouped / on row | 4.83 / 5.38 | 6.03 / 4.94 |
| White on the tint fill (your bubble, Allow, the selected row) | 5.57 | 5.31 |
| Label on the secondary permission button | 18.21 | 10.69 |
| Label on a code block | 19.08 | 11.45 |
| Initials on each of nine avatar colours (white or black, whichever is higher) | all ≥ 4.5 | all ≥ 4.5 |

| State | Why |
| --- | --- |
| Sidebar | Default: agents, Add Agent…, chats |
| No agents | One panel in the detail with the three kinds and an Add Agent button, because there is nothing else to do |
| No chats | "No Chats" in the list, and the detail asks to pick an agent |
| Load failed | A banner with Retry, because the person can retry and cannot fix it |
| Details popover | The ⓘ button informs and never navigates (`LIST-08`); Edit Agent… is one step further |
| Blank chat | Title "New chat", the agent highlighted, nothing yet in the list |
| Working | "Working…" at the end of the transcript; the send button becomes Stop and no second message can be sent |
| Stopped | A note "You stopped the agent."; a waiting request reads "Stopped before you answered." |
| Timed out | A note that the agent did not answer, the message kept so it can be sent again |
| Fresh session | A note that the chat started afresh because the agent could not reload it |
| Removed agent | The chat opens read-only with "Removed agent" in the strip and a sentence in place of the composer; Delete Chat stays in the menu |
| Permission request | Card at the point of asking; replaced by "You chose …" once answered |
| Write something first. | Red sentence above the composer; nothing is created |
| Type picker | Three rows with a sentence each, and the note that the type cannot be changed |
| Form, invalid | One red sentence under the section; the field's text is red; Save unavailable |
| Form, Save refused by the machine | The same sentence in the same place; the form stays and keeps its text |
| Discard | Action sheet (a popover at wide widths): Discard Changes; Keep Editing, Escape or an outside click keeps editing |
| Remove agent | Alert, by kind, over the form; Remove red |
| Delete chat | Alert, by kind; a second alert when background work is held |
| Docker down | Form note and Save off; in a chat the panel with a field and Try Again replaces the composer and the transcript stays; other kinds unaffected |

## Verify

**Self-test (Measured):** 175 checks pass (125 on the stories, 50 on colour). Defects found by the self-test and by looking, and fixed: the secondary permission button in dark mode was 3.77:1 (tint on grey) and now uses the label colour; a Menu cannot render with `ImageRenderer`, so `--render` draws only its label; "Choose…" wrapped onto two lines at 360 points and the picture's value was cut to a stroke at 320, so an empty picture now shows only the button; a blank send left spaces in the composer; the discard popover overlapped the form at wide widths and is now anchored under Cancel. The independent review's findings are below.

**Live input:** not driven. Shortcuts exist in the code (⌘N, ⌘S, Escape, ⌘.) and were not exercised with real key events.

**Layout (Measured by image):** window 980×680, iPhone 393×852, landscape 852×393, iPad mini 744×1133, iPad 11" 834×1194, minimum 360×420, light and dark, for the default chat and 26 states at the phone and the minimum, with fourteen states also at the wide window, and 320×480 (below the minimum) for the default chat and a form. Before embedding, the designer looked at contact sheets of the images: every state at the phone size in at least one appearance, the default chat in both appearances at every size, the wide-window states in one appearance, and the minimum for the main, form, discard, menu and Docker states. The other appearance of a state was rendered by the same code and not each viewed.

## External review

One read-only reviewer (Opus) was told not to read the shipped app's `src/`, `server/`, `openrpc.json`, `dist/` or `e2e/`. It re-rendered all 116 images then in the vault from the current Swift with the designer's keys: every one was byte-identical, and its own contrast calculation matched the colour table. Its findings, and what was done (all images and the self-test were re-run afterwards; they were re-rendered again, so the vault's images are the current Swift's):

| Finding | Disposition |
| --- | --- |
| A removed agent's chat opened as "No Chat Open", with no way to read or delete it | Fixed: it opens read-only with "Removed agent", a sentence in place of the composer, Delete Chat kept; story 007 and a check added |
| A draft typed in one chat was sent to another; Return could send while the agent worked | Fixed: a draft per chat and per blank chat; one message at a time; checks added |
| Choosing a permission answered the last request, not the one tapped; a waiting request left Send showing; Stop's effect on it undefined | Fixed: answered by position; waiting counts as working with Stop offered; Stop marks it stopped; what Delete and a restart do is **open** in the index |
| ⓘ opened the edit form (`LIST-08`: an info button only informs) | Fixed: a details popover with Edit Agent…; decision 011 rewritten |
| The sidebar was an inset-grouped list with caps headers and a full-width selection (`NAV-05`, `TYPE-13`) | Fixed: a sidebar list with tint pills and Headline headings |
| Two filled permission buttons (`CTRL-02`), refusal grey where the story said plain | Fixed: one filled, other allowing options grey, a refusal plain |
| The folder was checked before Environment though drawn after it (`FORM-20`) | Fixed: order follows the drawing; check added |
| Remove Token then typing a new token saved no token | Fixed; check added |
| MCP rows were static text in the live window; `https://` alone and `ws://:5424/acp` passed | Fixed: live fields for name, command, arguments and address (not driven); hosts required; checks added. Headers and per-server environment are **not drawn** (Known limits) |
| Deleting the open chat mid-turn left the work indicator on | Fixed; check added |
| Try Again did nothing with an empty address; the panel hid a readable transcript; the refused-send sentence was unreachable | Fixed: Try Again always retries; the panel replaces only the composer; story 017 corrected to say nothing can be sent |
| Initials were checked at 3:1 though 15 pt bold is not large text; header avatar initials were 8.4 pt; type-picker glyphs were 1.72–2.54:1 | Fixed: the check is 4.5:1 (all nine colours pass), avatar initials at least 11 pt, picker glyphs chosen by contrast |
| The chat row dropped "working in the background" from its label; the agent row had no selected trait | Fixed |
| The tools row had a chevron that opened nothing; thoughts were cut to two lines with no way to expand | Fixed: no chevron until an expanded view is designed (**open**); thoughts shown in full |
| At the minimum size the Docker panel was clipped | Fixed by the compact panel; looked at in the minimum image |
| At 320 wide the Picture value was cut to a stroke | Fixed; 320×480 is now rendered (the NFR still says 360×420, `LAYOUT-12` 320: **open**, the 320 renders hold together except where noted) |
| The permission card fills the transcript at the minimum size and in landscape, hiding its context | **Accepted**: the card is as tall as its three buttons; a Known limit |
| Plan card and file row were white on white in light mode; the plan header sat 16 pt off the text column | Fixed: they sit on the grouped fill, and the header is inside the card |
| A load failure at wide width said "pick an agent" while the sidebar showed none | Fixed: "Nothing to Show" |
| "New chat" in the bar against "New Chat" in the empty state | Fixed: the empty state reads "Start a Chat" |
| Blank-send images showed no placeholder; the form-error alt text described an error the image did not show | Fixed: the blank send clears the spaces; the form-error state now shows the user-name-and-password sentence |
| About five story checks tested constants or sample data | Fixed or replaced with checks that drive the engine; unused views (segmented control, search field, toast, chips, source view, row) removed from the file |
| Story criteria without a check or design: a link opening outside the app, a send failure other than Docker, a loading state, MCP headers and environment | The timeout, fresh-session and stopped notes were added with checks. The rest are **not designed** and listed in Known limits |
| Product questions not recorded (background work, a waiting request on Stop or restart, sending while working, requests in other chats, Return, attachments, sign-in, modes, file access, the Docker address's home, masking environment values) | Recorded in the index's Open questions |
| `INPUT-08`: Return starts a new line in a text area | **Open**: the prototype's Return sends; recorded in the index |
| Long content had no rule in the design, and the first render of the new state showed two faults (**Measured by image**, found by the designer's own look, not by the external reviewer): the code box's text set its width and widened every paragraph of the reply beyond the phone, and a long agent name made the composer's placeholder wrap to three lines | Fixed: the box takes the width it is given and clips its text; past 28 characters the placeholder says "Message the agent" and the strip above names the agent (cutting it to one line would have lost "or stop" in the other placeholder, so it was not done). Decision 013 and the NFR record the rule; 15 checks assert it |
| Cross-app component size pass (shared spec): rows ran 52 to 56 with 8 pt or no vertical padding, the info button 48×56, the alert 280, the sidebar 280 to 340, the bar content sat 3 pt high, markdown H1 22 semibold, initials could be 11 pt, sidebar header gap 20, form gap 28 | **Fixed** against the spec: rows min 44 with v10 and a 2 pt line gap, info button 44×44, alert 270, bar content centred in its 50, H1 22 bold, initials at least 13 pt, header top 22, form gap 24, type-picker glyph 14 semibold. All 148 images re-rendered from the changed Swift after a byte-identical reproduction of the committed ones. One deviation: the shared sidebar width (`min(280, max(200, w × 0.286))`) was tried and rejected, because at 980 it cut chat titles to about 14 characters ("Why is the ni…") and the Build Bot address to "ws://buil…5424/acp", so a person could no longer tell chats apart (stories 001 and 004); the wider 280 to 340 sidebar is kept. Left alone as one-app components: avatar 36, permission card, composer, transcript bubbles |


## Handoff specs

- **Layout:** `ui-split-view` with `sidebar` and `detail` slots (`LAYOUT-13`); one column below 700. A form sheet (`MODAL-18`), not a pushed screen, for the type picker and the form.
- **Platform controls to use:** `ui-list variant="sidebar"` for the sidebar with an avatar, `ui-section` and `ui-row` for the forms (`footer-tone="error"` for errors), `ui-empty-state`, `ui-banner` with a Retry, `ui-alert`, `ui-action-sheet`, a pull-down menu for the chat's actions and for Add Variable and Add MCP Server, a text field with a trailing pull-down for the image, and a multi-line text field for the composer. In SwiftUI terms: `NavigationSplitView`, `List(selection:)`, `Form`, `.sheet` (form sheet), `.alert`, `.confirmationDialog`, `Menu`, `SecureField`, `TextField(axis: .vertical)`.
- **Keyboard and assistive technology (Judgement, untested):** Return sends; ⌘. stops; ⌘N adds an agent; ⌘S saves a form; Escape cancels a sheet and means Keep Editing in the discard popover; arrow keys move through the sidebar; new permission requests, "Working…" starting and ending, errors, and the result of Send and Delete are announced; each error is its field's description; the transcript is a list of items, each announced as a unit ("You: …", "Plan step … done", "3 tools, collapsed"); the avatar is hidden from VoiceOver because the name is in the row; Dynamic Type must be adopted (`TYPE-02`).
- **Editing fields:** address, command, folder, image, environment names and keychain service and account are identifiers, so no auto-capitalisation or correction (`FORM-10`); the composer does allow them. The token is a secure field with no autofill suggestion.
- **Streaming:** the transcript stays at the newest end while the person has not scrolled up; scrolling up stops following until the person returns to the end (Judgement; not prototyped).
- **UIKit mapping:** `NavBar` → `UINavigationBar`; `Avatar` → a circular image view; `Section_` and `Row` → inset-grouped cells; `AlertView` and `ActionSheet` → `UIAlertController`; `PermissionCard` and `ToolsRow` → custom cells in a diffable transcript; `FilledStyle` → a filled `UIButton.Configuration`.

## Known limits and decisions needed

- **Keychain items are typed:** a keychain row takes a service and an account typed by hand (the static render shows them as "service / account"). The product must say whether they are instead chosen from a list of what is in the keychain. Open question in the index.
- **Environment, header and MCP rows are inline:** a long list will be long, and MCP server details (arguments, environment, headers) are not shown beyond name and command or address. A pushed screen may be better.
- **"Always Allow":** it is shown as an option the agent offers. Where a person later sees and revokes what they allowed is not designed.
- **File changes and tool rows:** a file change row and a collapsed tool row (which says how many) cannot be opened: neither a diff nor the tools' input and output is designed. Both are open.
- **Not designed:** a link in a reply opening outside the app, a failure to send other than Docker, a loading state while the lists load, and the headers and environment of an MCP server.
- **Waiting request, Delete, restart:** what Delete or a restart does to a request that is waiting is undecided (Stop marks it stopped).
- **Below the minimum:** at 320×480 the remote form's rows fit but long values truncate; the permission card fills the transcript at the minimum size and in landscape.
- **Docker panel at the minimum:** at 360×420 the Docker panel takes most of the height and the transcript above it shows only a line or two.
- **Return sends:** `INPUT-08` says Return starts a new line in a text area; the prototype sends on Return.
- **Long chat:** "Show Earlier Messages" is drawn; loading, "read the whole item", and the cut-off item are not.
- **Long text:** a 48-character title truncates in the sidebar and header; the full title is the chat's title (not editable).
- **Long content, what is not measured:** the self-test asserts the rules, the fixtures and whether a line needs to scroll; it cannot measure how SwiftUI wraps or cuts text, so wrapping, the middle cut and the scroll boxes are judged from the images. The scroll boxes are static clipped stand-ins in the renders (`ImageRenderer` cannot draw a `ScrollView`); real touch scrolling and pinch zoom were not tested. A form field is a static one-line cut in the middle in the renders; the live field scrolls its own text. An 80-character name hides the agent's kind in the chat strip (the sidebar and the details still show it). SwiftUI breaks a long word at any character, so a URL wraps mid-word rather than at a slash.
- **Sidebar:** it cannot be hidden at wide widths, and chats are one list, not grouped by agent or day.
- **Narrow height:** at 360×420 the forms show about three sections at a time; they scroll.
- **Text sizes:** Dynamic Type was not tested; at larger sizes the stack will need to start at a wider width.
- **Sidebar wider than the shared column (deviation):** 280 to 340 against the shared `min(280, max(200, w × 0.286))`. The chat's title is how a person recognises it (decision 004), and the narrow column truncated every title in the default state. The port should keep the wider sidebar or let titles take two lines.
- **Contrast of Apple's own controls (Measured, not asserted):** this window draws no switch, segmented control or icon tile, so no stroke, ring or darker fill was removed or is needed; its controls (plain tint bar items, the tint-fill pill, the grey secondary button) were not changed. Where the shared spec removes contrast-driven strokes on standard controls, the ratios belong to Apple's control; none is measured here because none is drawn. The repo's token departures (`--label-secondary` at 0.75, Increase Contrast red and blue) are unchanged.
- **Hand-drawn dialogs, segmented controls and menus** instead of platform controls: accepted for the prototype (`ImageRenderer`); required at the port.

## Related

- Story: [Browse agents and chats](../stories/001-browse-agents-and-chats.md)
- Story: [Add an agent: choose the type first](../stories/002-add-an-agent.md)
- Story: [Connect a remote agent](../stories/003-connect-a-remote-agent.md)
- Story: [Run an agent in a container](../stories/004-run-an-agent-in-a-container.md)
- Story: [Run a program on this machine](../stories/005-run-a-program-on-this-machine.md)
- Story: [Edit an agent](../stories/006-edit-an-agent.md)
- Story: [Remove an agent](../stories/007-remove-an-agent.md)
- Story: [Keep or discard unsaved form changes](../stories/008-keep-or-discard-form-changes.md)
- Story: [Start a chat](../stories/009-start-a-chat.md)
- Story: [Send a message and follow the reply](../stories/010-send-a-message-and-follow-the-reply.md)
- Story: [Answer a permission request](../stories/011-answer-a-permission-request.md)
- Story: [Stop the agent](../stories/012-stop-the-agent.md)
- Story: [Come back to a chat](../stories/013-come-back-to-a-chat.md)
- Story: [Delete a chat](../stories/014-delete-a-chat.md)
- Story: [Give an agent environment and MCP servers](../stories/015-give-an-agent-secrets-and-tools.md)
- Story: [Give a container agent skills](../stories/016-give-a-container-agent-skills.md)
- Story: [Use agents when Docker is not available](../stories/017-use-agents-when-docker-is-down.md)
- Story: [Recover from a failure](../stories/018-recover-from-a-failure.md)
- Decision: [Agents has no agent-facing tools](../decisions/001-no-agent-facing-tools.md)
- Decision: [Pick the type first, and keep it](../decisions/002-pick-the-type-first-and-keep-it.md)
- Decision: [A chat exists once its first message is sent](../decisions/003-a-chat-exists-once-its-first-message-is-sent.md)
- Decision: [The first line names the chat](../decisions/004-the-first-line-names-the-chat.md)
- Decision: [Agents and chats, then the chat: two columns that collapse to a stack](../decisions/005-two-columns-that-collapse-to-a-stack.md)
- Decision: [Secrets stay in the keychain](../decisions/006-secrets-stay-in-the-keychain.md)
- Decision: [Check the form as you go, and the world on Save](../decisions/007-check-the-form-as-you-go-and-the-world-on-save.md)
- Decision: [Removal says what it takes with it](../decisions/008-removal-says-what-it-takes-with-it.md)
- Decision: [Permission requests are answered in the conversation](../decisions/009-permission-requests-are-answered-in-the-conversation.md)
- Decision: [Consecutive tool calls collapse into one row](../decisions/010-consecutive-tool-calls-collapse-into-one-row.md)
- Decision: [A tap starts a chat, an info button edits](../decisions/011-a-tap-starts-a-chat-an-info-button-edits.md)
- Decision: [Docker matters only to container agents](../decisions/012-docker-matters-only-to-container-agents.md)
- Decision: [Long content stays inside its box](../decisions/013-long-content-stays-inside-its-box.md)
