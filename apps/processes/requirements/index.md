---
type: requirements-index
status: "DRAFT"
---

# Processes product requirements

Processes shows what is running on the machine and how busy it is, and lets a person end a program that misbehaves.

## Objective

Let a person see at a glance what is using the machine, find the program responsible, and end it safely, with no doubt about which program was ended.

## Context

A single-user, local tool for the VOS desktop shell, in the spirit of Activity Monitor or Task Manager. There are no accounts and nothing is stored. The window has two views: **Processes** (a searchable, sortable list with an inspector and the two ways to end a program) and **This Machine** (usage tiles and the detail of processor, load average, memory, swap, disks, network and machine facts).

Grounded in a research brief of how the app behaves today, supplied for this work. The vault describes the intended product; where it differs from today's behaviour that is not a defect, and the questionable current limits are open questions below. No user research was done and none is claimed. Agents are given no access to processes ([decision](decisions/001-no-agent-access-to-processes.md)); there is therefore no API proposal.

## Stories

- [See what is running](stories/001-see-whats-running.md)
- [Find a process](stories/002-find-a-process.md)
- [Sort the list](stories/003-sort-the-list.md)
- [Choose how often to refresh](stories/004-choose-how-often-to-refresh.md)
- [Inspect a process](stories/005-inspect-a-process.md)
- [Follow a program's parent and children](stories/006-follow-parent-and-children.md)
- [Ask a program to quit](stories/007-ask-a-program-to-quit.md)
- [Force a program to stop](stories/008-force-a-program-to-stop.md)
- [End only the program I chose](stories/009-end-only-the-program-you-chose.md)
- [Understand why a program cannot be ended](stories/010-understand-why-a-program-cannot-be-ended.md)
- [See how busy the machine is](stories/011-see-how-busy-the-machine-is.md)
- [See each part of the machine](stories/012-see-each-part-of-the-machine.md)
- [Keep working when a reading fails](stories/013-keep-working-when-a-reading-fails.md)
- [Use a narrow window](stories/014-use-a-narrow-window.md)
- [Agents do not see or end processes](stories/015-agents-cannot-end-programs.md)
- [Remember my view settings](stories/016-remember-my-view-settings.md)

## Designs

- [Processes window](designs/001-processes-window.md) (UI; Swift prototype in [prototype/Processes.swift](prototype/Processes.swift))

## Decisions

- [Give agents no access to processes](decisions/001-no-agent-access-to-processes.md)
- [Two ways to end a program, and never silently the stronger one](decisions/002-two-ways-to-end-never-silently-escalated.md)
- [Confirm every ending, and say what it does](decisions/003-confirm-every-ending.md)
- [Hold the exact program, not its number](decisions/004-hold-the-exact-program.md)
- [Say why ending is unavailable instead of hiding it](decisions/005-say-why-ending-is-unavailable.md)
- [Sidebar, list and inspector: three columns that collapse to a stack](decisions/006-three-columns-that-collapse-to-a-stack.md)
- [Busiest first, ties by lower PID](decisions/007-busiest-first-ties-by-lower-pid.md)
- [Start every window the same way](decisions/008-start-every-window-the-same-way.md)
- [Keep the last good reading when a reading fails](decisions/009-keep-the-last-good-reading.md)
- [Stop reading when the window is put away](decisions/010-stop-reading-when-put-away.md)
- [Report the result of an ending in the inspector, not in an alert](decisions/011-report-results-in-the-inspector.md)
- [Put Terminate and Force Terminate under the inspector's header](decisions/012-actions-sit-under-the-header.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. A screen reader hears each row as name, PID, user, CPU and memory, hears why ending is unavailable, and hears the result of an ending. State is never shown by colour alone.
- **Responsive layout.** Three columns from 900 points wide, a hidden sidebar from 700, a stack of full-width columns below 700. Every function stays available down to 360 by 420 points.
- **Safety.** Ending a program is confirmed every time. Only the program the person chose can be ended, even if its PID is reused. Terminate is never turned into Force Terminate.
- **Load.** Readings never overlap. A window that is put away is not read. The refresh interval defaults to 2 seconds.
- **Failure.** A failed reading keeps the last good reading on screen and says so.
- **Privacy.** Nothing is persisted; selections do not survive a backend restart. Command lines are shown to the person who can already see them on this machine and are not offered to agents.
- **Readability.** Text meets 4.5:1 on its surface and graphics 3:1, in light and dark.

## Out of Scope

- Agent access of any kind to processes.
- Multi-select, kill by name or pattern, and renice or priority changes.
- History, graphs and alerts; per-disk and per-interface detail (disks and network are totals).
- Remembering view settings between windows.

## Open questions

- Should sort and refresh interval be remembered between windows? (Today they are not.) See [decision 008](decisions/008-start-every-window-the-same-way.md).
- With refresh set to Never, should there be a way to refresh once by hand? The design has none.  See [Known limits](designs/001-processes-window.md#known-limits-and-decisions-needed).
- Should a program that has only just started be endable before the next reading, rather than asking the person to choose it again? (Today it cannot.) See [Known limits](designs/001-processes-window.md#known-limits-and-decisions-needed).
- Should a program that is a zombie (already exited) show a link to its parent as the way to clear it, and should Terminate on a stopped process say it only arrives when the process continues? See [Known limits](designs/001-processes-window.md#known-limits-and-decisions-needed).
- Is a limit of 64 held programs right, and what should the person see if the oldest is dropped while another window still shows it?
- Should CPU above 100% be explained (a percentage of one core), for example by showing the core count beside it? See [Known limits](designs/001-processes-window.md#known-limits-and-decisions-needed).
- Disabled Terminate and Force Terminate are low contrast (1.73:1 in light, 2.41:1 in dark); should the reason line be promoted or the buttons drawn stronger? See [Known limits](designs/001-processes-window.md#known-limits-and-decisions-needed).
- Should Windows and macOS system processes be grouped or filtered (hide system processes, show only mine)? See [Known limits](designs/001-processes-window.md#known-limits-and-decisions-needed).
- Should the inspector offer Copy (command, PID) and Reveal the executable? See [Known limits](designs/001-processes-window.md#known-limits-and-decisions-needed).
- Should the list and the summary show a sparkline or history? Out of scope for now.
