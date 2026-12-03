---
type: requirements-index
status: "DRAFT"
---

# Terminal product requirements

Terminal gives a person a shell on the VOS host in a window: one terminal that fills the window, with the state of the session said plainly under it.

## Objective

Let a person run commands on the host from any VOS device as if the shell were local, and never leave them typing into a terminal that is gone.

## Context

A session is one shell, the host user’s own, started in their home folder. Whoever can open the app gets that shell, including every paired device. People use the Terminal window. Agents have no access to it.

Grounded in the user’s brief (a Swift-prototyped requirements vault in the style of the Skills vault) and a single research pass over the current app, done at the user’s request and returned as a plain-language brief. No requirements document for Terminal existed, so the stories describe the intended product as the brief and the product’s journeys imply it; where they go beyond today’s behaviour (the Session sheet, the key bar, the two confirmations) it is called out in the decision or open question.

## Stories

- [Open a shell](stories/001-open-a-shell.md)
- [Type and run commands](stories/002-type-and-run-commands.md)
- [Read the output](stories/003-read-the-output.md)
- [Follow the window size](stories/004-follow-the-window-size.md)
- [Know when the shell has ended](stories/005-know-when-the-shell-ended.md)
- [Recover from a failed start](stories/006-recover-from-a-failed-start.md)
- [Keep going through a dropped connection](stories/007-keep-going-through-a-dropped-connection.md)
- [Leave no shells behind](stories/008-leave-no-shells-behind.md)
- [Start fresh after a reload](stories/009-start-fresh-after-a-reload.md)
- [Copy and paste](stories/010-copy-and-paste.md)
- [Reach the keys a touch screen lacks](stories/011-reach-keys-a-touch-screen-lacks.md)
- [Make text follow the system Text Size](stories/012-text-follows-system-text-size.md)
- [Run several sessions](stories/013-run-several-sessions.md)
- [Check what I am running in](stories/014-check-what-i-am-running-in.md)
- [Keep heavy output from freezing the window](stories/015-keep-heavy-output-from-freezing-the-window.md)
- [Confirm before replacing a running shell](stories/016-confirm-before-replacing-a-running-shell.md)
- [Confirm a multi-line paste](stories/017-confirm-a-multi-line-paste.md)
- [Let agents use the terminal](stories/018-agents-and-shells.md) (Won’t have)

## Designs

- [Terminal sessions](designs/001-terminal-sessions.md) (API proposal; private to the window)
- [Terminal window](designs/002-terminal-window.md) (UI; Swift prototype in [prototype/Terminal.swift](prototype/Terminal.swift))

## Decisions

- [Keep agents out of the terminal](decisions/001-keep-agents-out-of-the-terminal.md)
- [One window, one session](decisions/002-one-window-one-session.md)
- [One full-width column, no sidebar or list](decisions/003-one-column-no-sidebar.md)
- [The canvas is always dark](decisions/004-the-canvas-is-always-dark.md)
- [A session lives while its window is heard from](decisions/005-a-session-lives-while-its-window-is-heard.md)
- [Say the state in a bar under the terminal](decisions/006-say-the-state-in-a-bar.md)
- [A key bar on touch widths](decisions/007-a-key-bar-on-touch-widths.md)
- [Hold what is typed while the connection is away](decisions/008-hold-what-is-typed-while-away.md)
- [Ask before the risky thing](decisions/009-ask-before-the-risky-thing.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. A screen reader announces the terminal’s latest lines, each status bar sentence, and “Copied”. Every control is at least 44 × 44 points; all text, the sixteen terminal colours and the cursor meet WCAG contrast (4.5:1 text, 3:1 cursor) in both appearances.
- **Responsive layout.** One column at every width, down to 320 by 320 points. The key bar appears while a shell is running when there is no hardware keyboard, and always below 700 points wide. The shell is always told the true columns and rows.
- **Reliability.** A dropped connection loses neither typed input nor, up to 384 KiB, output. A session never outlives its window by more than 3 minutes.
- **Limits.** At most 8 sessions; 5,000 lines of scrollback; 2–1,000 columns and 2–500 rows; one write at most 64 KiB; 1 MiB of typed input waits for a shell that is not reading.
- **Security.** The shell is the host user’s own and every paired device may open it. No agent operation exists. Output and exit news for one session never reaches another window’s screen.
- **Performance.** A command printing without end does not freeze the window, and Ctrl-C still reaches it.

## Out of Scope

- Tabs, split panes, profiles, a font or theme chooser, in-terminal search, and a shortcut list.
- Keeping a session across a reload.
- Any operation for agents.

## Open questions

- Should New Session… and closing the window ask first when a command is running, or only New Session? See [Known limits](designs/002-terminal-window.md#known-limits-and-decisions-needed).
- Should the terminal show a marker where output was lost, when a window is away for more than 384 KiB of output?
- Should typed input beyond 1 MiB be refused with a message, not dropped silently?
- How does the window learn that no hardware keyboard is attached, so the key bar shows on a full-screen iPad and hides when a keyboard is there? The prototype stands in with a flag and with width below 700. See [Known limits](designs/002-terminal-window.md#known-limits-and-decisions-needed).
- Should a multi-line paste always ask, or only when it contains a line break the shell would run? See [Known limits](designs/002-terminal-window.md#known-limits-and-decisions-needed).
- Should the window say how many sessions are open, so “8 terminals are open already” can be acted on from the window that was refused?
- Should a person be able to rename the window title to tell sessions apart, or show the running command or folder in it?
- Is 90 seconds the right time before a silent session may be replaced, given that the 3-minute limit exists for throttled background pages? See [Terminal sessions](designs/001-terminal-sessions.md).
- How should the on-screen keyboard behave: how does a touch user bring it up, how many rows remain while it is up, and where does the key bar sit above it? Not designed. See [Known limits](designs/002-terminal-window.md#known-limits-and-decisions-needed).
- Which keyboard route moves focus out of the terminal while a shell runs, beyond Command-I, -C, -V and -N, given that Tab and Esc belong to the shell?
- Should a bracketed-paste-aware shell be told a paste is a paste, and should the multi-line alert still ask then?
- Is the 3-minute silence limit right for a person who leaves a window in the background on purpose?
- Should the Session sheet show more (start time, shell version), or is it right that it only states facts the person cannot see elsewhere? See [Known limits](designs/002-terminal-window.md#known-limits-and-decisions-needed).
- Does a bell, a title set by a program, or a clickable link have a place in the window?
- Should the output after the shell has ended stay selectable and copyable? See [Known limits](designs/002-terminal-window.md#known-limits-and-decisions-needed).
