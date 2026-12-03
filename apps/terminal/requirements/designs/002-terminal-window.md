---
type: design
---

# Terminal window

Design handover for the Terminal window. The working prototype is [prototype/Terminal.swift](../prototype/Terminal.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`); none was drawn or captured anywhere else.

## How this was designed, and what the evidence is worth

| Label | Meaning |
| --- | --- |
| **Measured** | The self-test (`Terminal --selftest`, 127 checks, all passing) or a render produced it. |
| **Reviewed** | An independent reviewer found or confirmed it, then it was checked or fixed. |
| **Judgement** | The designer’s reasoning, not tested with people. |

**Sources, in order of authority.**

1. The vos [ui-styleguide](../../../../.claude/skills/ui-styleguide/SKILL.md) is the binding rulebook; rule IDs are cited as `NAV-07`, `MODAL-10`…. Its colours are the tokens in `tokens.css`, written out in the Swift.
2. The vault’s stories, decisions and index, which come from the user’s brief and one plain-language research brief about what Terminal does today (who uses it, what people do, what operations exist).
3. Apple’s guidance, fetched with Sosumi: [Alerts](https://developer.apple.com/design/human-interface-guidelines/alerts), [Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets), [Pull-down buttons](https://developer.apple.com/design/human-interface-guidelines/pull-down-buttons), [Layout](https://developer.apple.com/design/human-interface-guidelines/layout), [Color](https://developer.apple.com/design/human-interface-guidelines/color), [Typography](https://developer.apple.com/design/human-interface-guidelines/typography).

Where the repo departs from Apple on purpose (pre-Liquid Glass look, accessible red and blue), the repo wins.

**Not done:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, real iOS or iPadOS rendering, and a live window. The prototype is a macOS app: text is set at the ramp’s point sizes in the system font (the vos font, Inter, is not used), and the terminal canvas uses the system monospaced font at 13 points rather than the host’s terminal renderer. The shell in the prototype is a stand-in with about ten commands (`ls`, `stty size`, `git status`, `colors`, `seq`, `exit`, …) so states can be drawn and tested; the product runs the person’s own shell. In `--render`, key handling and the spinner are static; the live window handles key presses with `onKeyPress`. **Live pointer and keyboard input was not driven** in this pass (the machine’s screen was shared), so key handling, focus, keyboard shortcuts and `ProgressView` are reviewed in code only. Treat this as a well-checked proposal.

The design was made from the vault, the styleguide and the research brief, not from the shipped app’s source. The images come from a wrapper that calls the prototype’s own `--render` for a list of states and sizes (each in light and dark); it is a scratch script, not part of the vault.

## Discover

**Objective** (from the [index](../index.md)): let a person run commands on the host as if the shell were local, and never leave them typing into a terminal that is gone.

| Person | Need | Story |
| --- | --- | --- |
| Anyone opening Terminal | A shell, straight away | [Open a shell](../stories/001-open-a-shell.md) |
| Someone working | Keys, control keys, colour, full-screen programs | [Type and run commands](../stories/002-type-and-run-commands.md) |
| Someone reading output | Legible colour, scrollback | [Read the output](../stories/003-read-the-output.md) |
| Someone resizing or rotating | The shell knowing the size | [Follow the window size](../stories/004-follow-the-window-size.md) |
| Someone whose shell exited | To see it and start again | [Know when the shell has ended](../stories/005-know-when-the-shell-ended.md) |
| Someone refused a shell | A reason and a retry | [Recover from a failed start](../stories/006-recover-from-a-failed-start.md) |
| Someone on a flaky network | Not to lose the session | [Keep going through a dropped connection](../stories/007-keep-going-through-a-dropped-connection.md) |
| Someone moving text | Copy and paste | [Copy and paste](../stories/010-copy-and-paste.md) |
| An iPad user with no keyboard | Esc, Tab, Ctrl, arrows | [Reach the keys a touch screen lacks](../stories/011-reach-keys-a-touch-screen-lacks.md) |
| Someone curious about the environment | Shell, folder, size | [Check what I am running in](../stories/014-check-what-i-am-running-in.md) |
| Someone who slipped | A question before a shell is lost | [Confirm before replacing a running shell](../stories/016-confirm-before-replacing-a-running-shell.md) |

**Context:** a VOS window from 320 × 320 up, light and dark, pointer, touch and keyboard. The terminal itself is dark either way.

**Conventions (Judgement, from memory of these apps, not looked up):** the macOS Terminal shows nothing extra while a shell runs and a short message when it ends; terminal apps on iPad add a row of extra keys above the on-screen keyboard. The design borrows both: silence while running, one bar when something changed, extra keys on touch.

## Define

Principles (Judgement):

1. The terminal is the product: it fills the width and height, and nothing sits over its text ([decision](../decisions/003-one-column-no-sidebar.md)).
2. Silence while it works; one plain sentence in one place when it does not ([decision](../decisions/006-say-the-state-in-a-bar.md)).
3. Every state has one next step: New Session, Try Again, or nothing because it is automatic.
4. Touch gets the keys it lacks without a settings screen ([decision](../decisions/007-a-key-bar-on-touch-widths.md)).
5. Ask only when something would be lost ([decision](../decisions/009-ask-before-the-risky-thing.md)).
6. The canvas is always dark; the chrome follows the system ([decision](../decisions/004-the-canvas-is-always-dark.md)).

| Criterion | Tied to | Result |
| --- | --- | --- |
| Open: starting bar, running has none, prompt on the first line | Story 001 | **Measured**, 4 checks |
| Input: typing, Backspace, Return, Ctrl-C/D/L, Up/Down history, shell messages stay in the terminal | Story 002 | **Measured**, 13 |
| Output: all 16 colours drawn, scrollback capped at 5,000, only `rows` lines drawn, scrolling back, Latest, nothing dims | Story 003 | **Measured**, 9 |
| Size: columns and rows at 7 sizes, clamps, bars take rows, shell told the size | Story 004 | **Measured**, 13 (table below) |
| Reload: a new page starts empty with a prompt | Story 009 | **Measured**, 1 |
| Ended: three sentences, read only, New Session clears, asks only when running | Stories 005, 016 | **Measured**, 9 |
| Failed start: two sentences, Try Again, empty canvas | Story 006 | **Measured**, 4 |
| Away and starting: bar, every key held in order (text, Backspace, Ctrl chord, Esc, Return), output waits, both delivered in order | Story 007 | **Measured**, 8 |
| 3-minute limit; replaced and ended sentences; ended is read only | Story 008 | **Measured**, 4 |
| Copy needs a selection; Paste needs a shell; one-line paste; multi-line asks; CRLF and trailing breaks | Stories 010, 017 | **Measured**, 8 |
| Key bar: shown below 700, or at any width with no hardware keyboard, and only while running; seven 44 pt hit areas fit 320; Ctrl is for the next key only | Story 011 | **Measured**, 6 |
| Session admission: 8, replace after 90 s, refuse (60 s is not enough) | Story 013 | **Measured**, 4 |
| Session sheet: rows, size wording, status words | Story 014 | **Measured**, 3 |
| Canvas colours ≥ 4.5:1, cursor ≥ 3:1, selected line and chrome text ≥ 4.5:1, both appearances | Accessibility NFR | **Measured**, 41 (tables below) |
| Targets ≥ 44 pt: key bar keys, bar buttons, menu rows, nav items | `LAYOUT-03`, accessibility NFR | **Measured by image** |
| Keyboard shortcuts (Command-I, -C, -V, -N), focus, announcements | Accessibility NFR | **Not tested** (declared in the Swift, never pressed) |

## Develop

| Decision | Options | Evidence | Verdict |
| --- | --- | --- | --- |
| Overall structure | Library, list and detail like Skills; a tab strip of sessions; one column | The first two were reasoned only. A sidebar or list would show one row ([decision](../decisions/003-one-column-no-sidebar.md)); tabs duplicate the window manager ([decision](../decisions/002-one-window-one-session.md)). One column was built. | One column |
| Where state is said | A banner over the terminal; an alert; a bar under it | The bar was built and tried at 320 wide, where the sentence and button need three lines and a stacked layout ([decision](../decisions/006-say-the-state-in-a-bar.md)). Banners were reasoned only: they cover output. | Bar under the terminal |
| Ended terminal | Clear it; dim it; keep it as it was | A first build dimmed it to 60%: over the white window it turned grey, and after the fix an independent reviewer worked out that blue, red and “black” fall to about 2.6–2.8:1 when dimmed (**Reviewed**, hand-computed). Nothing dims now; the cursor goes and the bar says it ended. | Kept as it was, cursor hidden |
| Extra keys | A settings toggle; a key bar by width; a key bar by input | Width alone fails a full-screen iPad with no keyboard (**Reviewed**: the first build had no key bar at 744–1032 and 852). The rule is the missing hardware keyboard, which the prototype can only stand in for with a flag (`touch`) and width below 700. Seven hit areas of 44 pt fit 320 (**Measured**; the visible chips are 40 pt wide there). | Key bar when no hardware keyboard; running only |
| Where bars stack | Status bar below the keys; above them | A bar appearing under the keys pushed them up 59 pt mid-typing (**Reviewed**). Status bar above the keys. | Keys stay at the bottom |
| Where Copy, Paste and New Session live | Three bar buttons; a More menu | A third bar item would crowd a 320 title; the menu holds three rows and keeps the bar to Session and More (`NAV-10`). Tab and Esc belong to the shell, so Command-C, -V, -N and -I are the keyboard route (**Reviewed**: the first build had none). | More pull-down plus shortcuts; Copy unavailable without a selection |
| Selection | A tint wash; an inverted line | Coloured text on a 45% tint fell to 2.6–2.8:1 (**Reviewed**). Black on light is 18.82:1 (**Measured**). | Inverted line |
| Scrolled back | Jump automatically to new output; stay put with a Latest button | Moving the view under a reader’s eyes is worse than a button; typing also returns (**Judgement**, built). | Stay put, Latest button |
| Default answer of the red alert | Confirm; Cancel | A stray Return must not end a shell (`MODAL-13`, **Reviewed**). | Cancel is the default; Paste (not destructive) confirms |
| Session facts | None; a sheet; always visible | The sheet keeps the running state silent (principle 2) and shows facts on request, read only; its glyphs are quiet because nothing in it is tappable (`COLOR-06`). It scrolls when the window is shorter than its content (the 320 × 320 image). | Session sheet |
| Colour palette | Standard xterm colours; the iPadOS dark system colours | The xterm blues and black fail 4.5:1 on black. The system colours pass; the one exception is “black”, drawn as mid-grey (see Known limits). | System colours, 16 |
| Confirmations | Always ask; never ask; ask only when something is lost | Ask when a shell would end or several lines would run ([decision](../decisions/009-ask-before-the-risky-thing.md)). Red only for the destructive one: New Session, not Paste (`MODAL-12`). | Two alerts |

## The design

<img src="images/terminal-window-light.png" width="720" alt="Terminal at 980 by 640, light: the bar with Session and More, a black canvas with a short session, a green prompt, blue directories and red status letters, and a block cursor">
<img src="images/terminal-window-dark.png" width="720" alt="The same window, dark: the bar is dark, the canvas is unchanged">

<img src="images/terminal-window-menu-light.png" width="520" alt="The More menu under its button: Copy, Paste and New Session; the second-to-last line (the git status line) is selected and drawn inverted, black on light">
<img src="images/terminal-window-info-dark.png" width="520" alt="The Session sheet, dark: shell, started in, terminal type, size, scrollback, status">
<img src="images/terminal-window-colors-dark.png" width="520" alt="The sixteen terminal colours as swatches on the black canvas, dark">

<img src="images/terminal-window-new-session-light.png" width="360" alt="Alert: Start a new session? with Cancel and a red New Session">
<img src="images/terminal-window-paste-dark.png" width="360" alt="Alert: Paste 2 lines? with Cancel and a blue Paste, dark">
<img src="images/terminal-window-exited-light.png" width="360" alt="The shell exited: the output stays as it was without a cursor, and a bar says The shell exited with a New Session button">
<img src="images/terminal-window-away-dark.png" width="360" alt="The connection is away, dark: the bar says the host is not answering, and what was typed is held">

<img src="images/terminal-iphone-light.png" width="200" alt="iPhone, light: the terminal with seven extra keys under it">
<img src="images/terminal-iphone-ctrl-dark.png" width="200" alt="iPhone, dark: Ctrl is on and filled with the tint">
<img src="images/terminal-iphone-starting-light.png" width="200" alt="iPhone: starting, a spinner and Starting the shell… in the bar">
<img src="images/terminal-iphone-exited-dark.png" width="200" alt="iPhone, dark: The shell exited with code 2, New Session">
<img src="images/terminal-iphone-failed-light.png" width="200" alt="iPhone: an empty terminal and the bar 8 terminals are open already, with Try Again">
<img src="images/terminal-iphone-info-dark.png" width="200" alt="iPhone, dark: the Session sheet from the top, with the size as columns and rows">
<img src="images/terminal-iphone-scrolled-dark.png" width="200" alt="iPhone, dark: scrolled back, lines 301 to 341, with a Latest button over the bottom right">
<img src="images/terminal-iphone-replaced-light.png" width="200" alt="iPhone, light: This session was ended to make room for a new one, with New Session">
<img src="images/terminal-iphone-landscape-dark.png" width="360" alt="iPhone landscape, dark: 107 columns, no key bar">

<img src="images/terminal-ipad-11-light.png" width="260" alt="iPad 11 inch portrait, light, with a hardware keyboard: the terminal fills the window, 104 columns by 63 rows, no key bar">
<img src="images/terminal-ipad-11-touch-dark.png" width="260" alt="iPad 11 inch portrait, dark, no hardware keyboard: the same window with the key bar at the bottom, 104 columns by 60 rows">
<img src="images/terminal-ipad-11-flood-dark.png" width="260" alt="iPad 11 inch, dark: 400 lines of output scrolled; the newest lines at the bottom with the prompt">
<img src="images/terminal-min-dark.png" width="200" alt="Minimum 320 by 320, dark: 38 columns by 11 rows with the key bar">
<img src="images/terminal-min-ended-light.png" width="200" alt="Minimum, light: the ended bar, a two-line sentence with New Session on a line of its own, above the key bar">
<img src="images/terminal-min-info-light.png" width="200" alt="Minimum 320 by 320, light: the Session sheet fills the window; values sit under their labels and the list scrolls in the live window (the render clips it)">

More states, each in light and dark (replace `light` with `dark`): [iPad mini](images/terminal-ipad-mini-light.png), [iPad 13 inch](images/terminal-ipad-13-light.png), [iPhone connection away](images/terminal-iphone-away-light.png), [ended after 3 minutes](images/terminal-iphone-ended-light.png), [ended by a signal](images/terminal-iphone-signal-light.png), [failed with no sentence](images/terminal-iphone-failed-default-light.png), [Copied](images/terminal-iphone-copied-light.png), [wide window ended](images/terminal-window-ended-light.png), [wide window away](images/terminal-window-away-light.png), [iPhone landscape Session sheet](images/terminal-iphone-landscape-info-light.png), [iPhone landscape without a keyboard](images/terminal-iphone-landscape-touch-light.png), [minimum away](images/terminal-min-away-light.png), [minimum failed](images/terminal-min-failed-light.png).

**Screens.**

- **Terminal**: a 50 pt bar with an inline Headline title centred vertically in it (`NAV-07`), Session (`info.circle`, Command-I) and More (`ellipsis.circle`) as plain tint items (`NAV-10`); under it the canvas, black, 8 pt side margins and 4 pt top and bottom, 13 pt mono on 18 pt lines drawn from the top, the last line holding the cursor.
- **Key bar** (below 700, running): seven keys, 44 pt tall, a `fill3` chip each; Ctrl on is a tint fill with white text and turns off after the next key, including Return.
- **Latest**: a tint capsule, 44 pt high, over the bottom right of the canvas while the person is scrolled back.
- **Status bar**: only when the state needs it. Icon or spinner, one Subheadline sentence, a bold tint button where there is a next step. At narrow widths the button moves under the sentence.
- **More menu**: Copy (Command-C), Paste (Command-V), New Session… (Command-N; no ellipsis when it starts at once); a pull-down anchored under its button.
- **Session sheet**: a form sheet (`MODAL-18`), Done trailing, one inset-grouped card of six read-only rows, a Footnote footer; a floating card at compact widths, scrolling when short.
- **Alerts**: two, as in Develop; 270 pt wide, radius 14, Headline title, Footnote message, 44 pt buttons with Cancel leading (`MODAL-09` to `MODAL-13`).
- **Rows** (the Session sheet): minimum 44 pt, 16 pt side padding, 10 pt top and bottom, a 2 pt gap between a title and a value that goes under it (`LAYOUT-03`, `LIST-04`). The inline spinner is 20 pt (`FEED-04`).

**Never changes:** the black canvas and its undimmed colours, 13 pt mono on 18 pt lines at the default Text Size, the bar’s height and items, one-sentence status messages, destructive items red.

**Flexes:** the terminal takes all remaining height and width; columns and rows follow (table below); the key bar comes and goes at 700; the status bar grows from 44 pt to as many lines as its sentence needs.

**Grid by size (Measured, same function the shell is told the size from):**

| Window | Columns × rows | Key bar |
| --- | --- | --- |
| Window 980 × 640 | 123 × 32 | no |
| iPhone 393 × 852 | 48 × 41 | yes |
| iPhone landscape 852 × 393 | 107 × 18 | no |
| iPad mini 744 × 1133 | 93 × 59 | no |
| iPad 11″ 834 × 1194 | 104 × 63 | no (60 rows with the key bar, no keyboard) |
| iPad 13″ 1032 × 1376 | 130 × 73 | no |
| Minimum 320 × 320 | 38 × 11 | yes |

A status bar takes rows from the canvas: at 980 × 640 an exited shell’s bar costs 44.5 pt, so 29 rows remain after an exit. Rows and columns are re-sent to the shell on every such change.

**Colours** (**Measured**, WCAG, composited over the real surface):

| Pair | Ratio |
| --- | --- |
| Default text on canvas | 18.82 |
| The 16 colours on canvas: black 6.44, red 6.16, green 10.39, yellow 14.88, blue 5.76, magenta 5.96, cyan 12.20, white 13.80 | all ≥ 4.5 |
| Bright: black 9.50, red 7.45, green 12.42, yellow 16.50, blue 8.67, magenta 9.35, cyan 14.26, white 21.00 | all ≥ 4.5 |
| Cursor on canvas | 18.82 (needs 3) |
| Black on the inverted selected line | 18.82 |

| Pair | Light | Dark |
| --- | --- | --- |
| Primary label on the bar | 21.00 | 17.01 |
| Secondary label on the bar / on a sheet row | 5.16 / 5.16 | 5.95 / 5.27 |
| Secondary label on the sheet’s grouped background (header and footer) | 4.85 | 5.95 |
| Tint text on the bar / on a sheet row | 5.57 / 5.57 | 6.01 / 4.92 |
| Red text on the bar / on a sheet row | 5.38 / 5.38 | 6.03 / 4.94 |
| White on the Ctrl-on fill | 5.57 | 5.31 |
| Label on a key chip | 18.21 | 12.84 |

| State | Why |
| --- | --- |
| Starting | A spinner and a sentence; the canvas is empty because there is nothing to show |
| Running | No bar: nothing to say |
| Exited (0, N, signal) | Output stays as it was and the cursor goes; the sentence says which; New Session is the one next step |
| Ended (away too long) | Same, in red, because the person did not cause it |
| Failed | An empty canvas and the host’s sentence; Try Again |
| Connection away | The cursor is hidden because nothing is being sent, and the bar says typing is held; no button because it recovers by itself |
| Replaced | Same as ended, with its own sentence, so a person who did nothing wrong is told why |
| Scrolled back | The view stays; a Latest button returns; typing returns |
| Session sheet | Read only facts on request |
| Selection and Copied | Copy needs a selection; “Copied” confirms |
| Alerts | New Session while running; a multi-line paste |

## Verify

**Self-test (Measured):** 127 checks pass. Defects found and fixed on the way: the expected size at 980 × 640 and 393 × 852 had been guessed and was off by three columns and one row (the test was corrected to the measured grid, then confirmed by formula); the key bar’s half-point separator was not subtracted from the canvas height; a status sentence of three lines at 320 was clipped because the bar was assumed to be 44 pt tall (the layout now estimates its height and the canvas gives way); the ended canvas was dimmed over the white window and turned grey (now dimmed over black); the colour swatches used a block character that left seams (now drawn as filled cells); a paste test reused state from the previous check. After the review: the self-test had weak checks (the “cursor hidden while away”, “key bar fits” and “info is read only” checks asserted something else or a constant) and they now call the real code; held input applied Backspace and Esc immediately and put a held Ctrl on the first held character, and now every key waits in one ordered queue; Ctrl stayed armed after Return and key-bar keys; a CRLF paste was not counted and a trailing newline added a line.

**Live input:** not driven, as stated at the top. `onKeyPress`, Return, Backspace, Escape on the alert, focus ring on a key, and the spinner animation are untested.

**Layout (Measured by image):** window 980 × 640, iPhone 393 × 852, landscape 852 × 393 (with and without a keyboard), iPad mini, 11″ (with and without a keyboard) and 13″, and the 320 × 320 minimum, light and dark. The 320 × 320 key bar’s visible chips are 40 pt wide with 44 pt hit areas.

## External review

Two read-only reviewers (Opus) were told not to read the shipped app. Round 1 was cut short at my request: it read the code, built the prototype and ran the self-test (it confirmed the 112 checks and every quoted number then), but **did not view the images**. Round 2 viewed them (below). Findings of round 1:

| Finding | Disposition |
| --- | --- |
| No keyboard route out of the terminal (Tab and Esc belong to the shell; Session and More had no shortcut; no Copy, Paste, New Session keys) | Fixed in the prototype: Command-I, -C, -V, -N. Added to stories 002, 010, 014, 016. Never pressed live; the index records the wider question of a focus-escape key as open |
| Replacing a session after 45 s contradicts the 3-minute limit that exists for throttled background pages; the replaced window had no true sentence | Fixed: 90 s (decision 005, story 013, API proposal), a `replaced` state and sentence (story 008). Whether 90 s is right is open on the index |
| Held input was not in order: Backspace dropped, Esc/Tab/Up/Down applied at once, held Ctrl hit the first held character, nothing held while starting | Fixed: one ordered key queue, also used while starting; tests added |
| Dimmed output (60%) and a tint selection wash fell to about 2.6–2.8:1 for blue, red and “black” (hand-computed) | Fixed: nothing dims; the selected line is inverted (18.82:1); checks added |
| Self-test overstated: weak or constant assertions, a state table that said the cursor stays while the code hid it | Fixed: real assertions, table corrected, count restated (126) |
| Scrollback (a Must criterion) and the on-screen keyboard were not designed | Scrolled-back state and Latest button designed and tested; **on-screen keyboard not designed**, recorded in Known limits and as an index question |
| Session sheet: no scroll view (taller than 320 × 320), “Ended” for a failed start, tinted glyphs on read-only rows, “123 × 32” unlabelled, a floating card at compact width | Fixed: scrolls, six status words that match the bar, quiet glyphs, “123 columns, 32 rows”. The floating card at compact width is **accepted**, as in the Skills window |
| The red alert’s default was the destructive answer (`MODAL-13`) | Fixed: Cancel is bold and the default for New Session; Paste, not destructive, confirms |
| Story wording: “draw correctly” unverifiable; story 009 did not say when the old session ends; 003 fixed 13 pt while 012 scales it; 015 should be Must; CRLF paste uncounted, trailing newline counted; Ctrl stayed armed | Fixed: programs named, 3-minute bound, “at the default Text Size”, 015 is Must, `pasteLines` tested, Ctrl disarms |
| Copied toast floats over the terminal text | **Accepted**: transient (1.6 s) and announced; the only overlay on the canvas |
| The away bar resizes full-screen programs on every connection blip | Open: the size is held while away, so drawn rows differ from the shell’s meanwhile (Known limits) |
| “New Session…” had an ellipsis when it starts at once | Fixed: ellipsis only when it asks (`WRITE-17`) |
| The convention sentence named iTerm wrongly | Corrected and marked as from memory |
| Images could not be reproduced | Fixed: the list of images with sizes and `--keys` is below |
| 64 KiB write limit versus a large paste | Added to the API proposal: sent as several writes in order |

Round 2 viewed the images (it sampled about 45 of the 66 then, both appearances of every main state, and checked pixels of all 66 for light/dark), confirmed all 66 re-render byte-identical, and confirmed the 126 checks and every quoted table. Its findings:

| Finding | Disposition |
| --- | --- |
| The key bar is chosen by width, so a full-screen iPad or iPhone landscape without a keyboard has no Esc, Ctrl or arrows | Fixed: the rule is no hardware keyboard, stood in for by a `touch` flag and width below 700; story 011, decision 007, the index and Known limits say so; iPad and landscape images without a keyboard added |
| Bar titles sat 44 pt (Terminal) and 23 pt (Session) off centre in every image | Fixed: the title is padded by the wider side on both sides. The same defect exists in the Skills prototype this one borrows from; not touched |
| The Session sheet was 592 pt tall for 400 pt of content, and its top edge cut through the title | Fixed: it is sized to its content (412 pt), capped by the window |
| A status bar appearing pushed the key bar up 59 pt | Fixed: the status bar sits above the key bar |
| The “key bar fits” check was still a constant | Fixed: it uses the constants the view uses (hit area 44, inset 2). The visible chips are 40 pt wide at 320, said above |
| 320 × 320 sheet broke values (“xterm-256 / color”, “Home / folder”), and cut a row | Fixed: a long value goes under its label and identifiers stay on one line. The render still clips the list at 320 tall because `ImageRenderer` cannot draw a scroll view; the live window scrolls |
| Landscape sheet loses its bottom corners and footer | **Accepted** for the render for the same reason; the sheet scrolls live |
| Criteria table summed to 125 (story 009 had no row) | Fixed |
| Contrast table omitted the tightest pair (4.85) | Fixed |
| `scroll:<n>` missing from the `--keys` list in the Swift header | Fixed (also `replaced`, `touch`) |
| Two alt texts were loose (min-ended, window-menu) | Fixed |
| Everything in round 2 was a visual or evidence finding; none depended on the shipped app | Nothing discarded |

### Shared component spec pass

The cross-app component sizes were applied to this prototype. All 70 images were re-rendered from the changed Swift (the recipe was first proved by re-rendering committed images byte-identically) and the main window in both appearances, the key bar on a phone, the 320 minimum and the New Session alert were viewed; nothing clips, wraps or overlaps. The self-test still passes (127 checks; no size it asserts changed).

| Finding | Disposition |
| --- | --- |
| The bar's title and items sat in the top of the 50 pt bar (title centre at 22 instead of 25) | Fixed: the bar content is centred in 50 pt (`NAV-10`); every image shows the title 3 pt lower |
| Rows and Session rows used 8 pt vertical padding and a 1 pt line gap | Fixed: 10 pt and 2 pt (`LAYOUT-03`, `LIST-04`) |
| Alerts were 280 pt wide | Fixed: 270 (`MODAL-09`, decision D5) |
| The render's spinner stand-in was 16 pt | Fixed: 20 pt inline (`FEED-04`) |
| Standard controls drawn with contrast-driven strokes or darker fills (decision D1) | None existed here: the key chips are a plain `fill3` and Ctrl on is the tint fill; nothing to remove. The terminal's ANSI palette and cursor contrast are the product's content and are kept |
| Not applicable | Columns (D6), search, segmented control, switch, sidebar, tiles, action bar (D2: the app has none), banner (the status bar is a full-width bar, not a card), toast (already 44 pt, radius 14) |



**Reproducing the images.** Each is `Terminal --render <name>-<light|dark>.png --size WxH --appearance <light|dark> --keys '<script>'`, prefixed `terminal-`. The name, size and `--keys` of each state:

```
window            980x640   demo                              window-menu       980x640   demo,select,menu
window-info       980x640   demo,info                         window-colors     980x640   run:colors,run:echo $TERM,type:ls
window-new-session 980x640  demo,alert:new                    window-paste      980x640   demo,alert:paste
window-exited     980x640   run:ls,exit:0                     window-ended      980x640   demo,ended
window-away       980x640   demo,away,type:git pull           iphone            393x852   demo
iphone-ctrl       393x852   demo,ctrl                         iphone-starting   393x852   starting
iphone-exited     393x852   run:ls,exit:2                     iphone-signal     393x852   run:ls,signal:SIGKILL
iphone-ended      393x852   demo,ended                        iphone-failed     393x852   fail:8 terminals are open already. Close one first.
iphone-failed-default 393x852 fail                            iphone-away       393x852   demo,away,type:git pull
iphone-info       393x852   demo,info                         iphone-copied     393x852   demo,select,copied
iphone-scrolled   393x852   flood,scroll:60                   iphone-replaced   393x852   demo,replaced
iphone-landscape-info 852x393 demo,info                       iphone-landscape  852x393   demo
ipad-mini         744x1133  demo                              ipad-11           834x1194  demo
ipad-13           1032x1376 demo                              ipad-11-flood     834x1194  flood
min               320x320   demo                              min-ended         320x320   demo,ended
min-info          320x320   demo,info                         min-away          320x320   demo,away
min-failed        320x320   fail:8 terminals are open already. Close one first.
```

## Handoff specs

- **Layout:** one column. `ui-navbar` above a terminal canvas (xterm.js in the port), `ui-banner`-style status bar below, a key bar of seven `ui-button` keys; one column down to 320 × 320 (`LAYOUT-11`).
- **Platform controls to use:** a pull-down menu for More, `ui-alert` for the two confirmations, a form sheet for Session with an inset-grouped `ui-list` and `ui-row` values, `ui-spinner` in the bar. In SwiftUI terms: `.menu`, `.alert`, `.sheet` with a `List(.insetGrouped)`, `ProgressView`, `onKeyPress` or a UIKeyCommand set on a focused view.
- **Keyboard and assistive technology (Judgement, untested):** the terminal takes focus when its window gains focus; Tab goes to the bar’s button when no shell runs; Return cancels the New Session alert and confirms the Paste alert, Escape cancels either; Return closes the Session sheet; Command-I, -C, -V and -N are the keyboard route to Session, Copy, Paste and New Session while the terminal has focus; the canvas is one element named “Terminal” whose value is its last lines; the status bar is announced when it appears and an error one is prefixed “Error”; “Copied” is announced; the key bar keys carry names (“Escape”, “Control, on”, “Up arrow”). Text size must follow Dynamic Type and the terminal re-measures columns and rows when it changes (story 012; not prototyped).
- **Editing fields:** none. The terminal has no text fields; typing goes to the shell.
- **UIKit mapping:** `NavBar` → `UINavigationBar`; the canvas → the terminal renderer in a `UIView`; `KeyBar` → an `inputAccessoryView`-style bar; `AlertView` → `UIAlertController`; `InfoSheet` → a form-sheet `UIViewController` with an inset-grouped table; `PullDown` → `UIMenu` on a bar button.

## Known limits and decisions needed

- **Apple's own contrast (D1):** the standard controls take Apple's look with no extra strokes or darker fills. This app drew none, and every chrome pair the self-test asserts (key chips, tint items, red, Ctrl on) still reaches 4.5:1, so no failing ratio is added. The repo's token departures (`--label-secondary` 0.75, Increase Contrast red and blue) stay.
- **Black is grey:** palette entry 0 (“black”) is drawn as mid-grey (6.44:1) so black text on a black canvas stays readable. Programs that print black on black will show grey on black. Whether to ship the true colour is a product decision.
- **Close with a running command:** the prototype asks before New Session but nothing asks before closing the window while a command runs. The window manager owns closing; whether Terminal may ask is open.
- **On-screen keyboard:** not designed. How a touch user brings it up, how many rows remain while it is up, and where the key bar sits above it are open (index).
- **Scrolling back:** designed with a Latest button; how a drag or a trackpad scrolls, and what a scrolled-back view does when a full-screen program runs, are not.
- **Away and resizing:** while the connection is away the size is held, so a full-screen program may be drawn at the old size until it returns.
- **Key bar and hardware keyboards:** the real rule is “no hardware keyboard”. The prototype can only stand in with a flag and with width below 700, so a keyboard-less iPad shows it (`touch`) but a keyboard-attached device under 700 points wide also does. How the signal is read is open (index).
- **Selection:** the prototype selects a whole line, to draw a state. How selection works on touch and with a pointer is not designed.
- **Ended output:** the output stays as it was after the shell ended; whether it stays selectable is open.
- **Multi-line paste:** the alert shows a count. Whether it should show the lines is open.
- **Lost output:** when the window was away longer than the host keeps (384 KiB), the output simply resumes later; the design does not mark the gap.
- **Text sizes:** Dynamic Type was not tested; at the largest sizes 38 columns at 320 wide shrinks further.
- **Replacement time:** 90 seconds before a silent session may be replaced is a judgement from the 3-minute and one-timer-a-minute limits, not a measured figure.
- **The stand-in shell:** a handful of commands. Full-screen programs, wrapping of long lines, and ANSI cursor movement are not drawn.

## Related

- Story: [Open a shell](../stories/001-open-a-shell.md)
- Story: [Type and run commands](../stories/002-type-and-run-commands.md)
- Story: [Read the output](../stories/003-read-the-output.md)
- Story: [Follow the window size](../stories/004-follow-the-window-size.md)
- Story: [Know when the shell has ended](../stories/005-know-when-the-shell-ended.md)
- Story: [Recover from a failed start](../stories/006-recover-from-a-failed-start.md)
- Story: [Keep going through a dropped connection](../stories/007-keep-going-through-a-dropped-connection.md)
- Story: [Leave no shells behind](../stories/008-leave-no-shells-behind.md)
- Story: [Start fresh after a reload](../stories/009-start-fresh-after-a-reload.md)
- Story: [Copy and paste](../stories/010-copy-and-paste.md)
- Story: [Reach the keys a touch screen lacks](../stories/011-reach-keys-a-touch-screen-lacks.md)
- Story: [Make text follow the system Text Size](../stories/012-text-follows-system-text-size.md)
- Story: [Run several sessions](../stories/013-run-several-sessions.md)
- Story: [Check what I am running in](../stories/014-check-what-i-am-running-in.md)
- Story: [Confirm before replacing a running shell](../stories/016-confirm-before-replacing-a-running-shell.md)
- Story: [Confirm a multi-line paste](../stories/017-confirm-a-multi-line-paste.md)
- Decision: [One window, one session](../decisions/002-one-window-one-session.md)
- Decision: [One full-width column, no sidebar or list](../decisions/003-one-column-no-sidebar.md)
- Decision: [The canvas is always dark](../decisions/004-the-canvas-is-always-dark.md)
- Decision: [A session lives while its window is heard from](../decisions/005-a-session-lives-while-its-window-is-heard.md)
- Decision: [Say the state in a bar under the terminal](../decisions/006-say-the-state-in-a-bar.md)
- Decision: [A key bar on touch widths](../decisions/007-a-key-bar-on-touch-widths.md)
- Decision: [Hold what is typed while the connection is away](../decisions/008-hold-what-is-typed-while-away.md)
- Decision: [Ask before the risky thing](../decisions/009-ask-before-the-risky-thing.md)
