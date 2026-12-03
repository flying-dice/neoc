---
type: requirements-index
status: "DRAFT"
---

# Telemetry product requirements

Telemetry is where a developer or operator reads what the platform recorded about app activity: the calls apps made, step by step, and the log lines written around them.

## Objective

Let a person see what happened and why something failed, quickly and without leaving the window. Give agents a bounded, read-only way to do the same.

## Context

The platform records two kinds of thing about app activity. A **trace** follows one call from the page, through the host, to the backend; it is made of **spans** (steps), each run by one **layer** (Page, Host or Backend). A **log** is a line of text with a severity, written by a layer, usually inside a call. Telemetry only shows them; it records and stores nothing of its own. The host keeps them in memory until it restarts. A Try It area makes harmless sample calls so a person can see a trace.

Grounded in a brief written from a read of the current app, done at the user's request. The brief describes today's behaviour; this vault describes the intended product, so differences are not defects. Where today's limits might be product decisions they are open questions, not requirements.

## Stories

- [Browse traces](stories/001-browse-traces.md)
- [Find a trace](stories/002-find-a-trace.md)
- [Show only failed traces](stories/003-show-only-failed-traces.md)
- [Read a trace’s timeline](stories/004-read-a-traces-timeline.md)
- [See which layer a step ran in](stories/005-see-which-layer-a-step-ran-in.md)
- [Read a step’s details](stories/006-read-a-spans-details.md)
- [Read a trace’s logs](stories/007-read-a-traces-logs.md)
- [Browse logs](stories/008-browse-logs.md)
- [Filter logs by level and writer](stories/009-filter-logs-by-level-and-writer.md)
- [Find a log](stories/010-find-a-log.md)
- [Jump from a log to its trace](stories/011-jump-from-a-log-to-its-trace.md)
- [Copy details for a report](stories/012-copy-details-for-a-report.md)
- [Generate sample traces](stories/013-generate-sample-traces.md)
- [Stay current while reading](stories/014-stay-current-while-reading.md)
- [Recover when telemetry cannot be read](stories/015-recover-when-telemetry-cannot-be-read.md)
- [Know how long data is kept](stories/016-know-how-long-data-is-kept.md)
- [Read telemetry as an agent](stories/017-read-telemetry-as-an-agent.md) (Could have)
- [Narrow a trace’s logs by severity](stories/018-narrow-a-trace-by-severity.md) (Could have; not prototyped)
- [Clear recorded telemetry](stories/019-clear-recorded-telemetry.md) (Won't have)

## Designs

- [Agent telemetry](designs/001-agent-telemetry.md) (API proposal; nothing of it exists for agents today)
- [Telemetry window](designs/002-telemetry-window.md) (UI; Swift prototype in [prototype/Telemetry.swift](prototype/Telemetry.swift))

## Decisions

- [Keep telemetry read-only](decisions/001-keep-telemetry-read-only.md)
- [Sidebar, list and detail: three columns that collapse to a stack](decisions/002-three-columns-that-collapse-to-a-stack.md)
- [Telemetry is kept in memory on the host](decisions/003-telemetry-is-kept-in-memory-on-the-host.md)
- [A failure is said in words, counted, and coloured red](decisions/004-a-failure-is-said-in-words-and-counted.md)
- [Bars share the trace’s own time line](decisions/005-bars-share-the-traces-own-time-line.md)
- [Layers are named, and drawn with a glyph and a colour](decisions/006-layers-are-named-and-drawn-with-a-glyph.md)
- [Filters belong to the window](decisions/007-filters-belong-to-the-window.md)
- [Copy Details copies JSON and says what it did](decisions/008-copy-details-is-json.md)
- [Ask before a probe breaks the page](decisions/009-ask-before-breaking-the-page.md)
- [Refresh quietly while the window is visible](decisions/010-refresh-quietly-while-visible.md)
- [Agent reading, if built, is bounded and read-only](decisions/011-agent-reading-if-built-is-bounded-and-read-only.md)

## Non-functional requirements

- **Accessibility.** Every control is reachable by keyboard. A failure is never conveyed by colour alone: it is also written, counted and given a glyph. A screen reader hears each row's name, app, duration, step count and failures, and each timeline step's layer, duration and status. Copy results and read errors are announced. Text is at least 4.5 to 1 and graphics at least 3 to 1 against their surface, in light and dark.
- **Responsive layout.** Three columns from 900 points wide, two with a sidebar button from 700, a stack of full-width columns below that, down to 360 by 420. Every function stays available at every width.
- **Reading stays put.** A refresh never moves the list, closes an open detail, or lets an older read replace a newer one.
- **Bounds.** A list shows at most 100 traces or 300 logs; the window says when it is showing fewer than exist.
- **Honest data.** The window says the record is temporary and where it lives, and never shows a failed read as an empty system.
- **Secrets.** Telemetry shows values as recorded; see the open question on masking.

## Out of Scope

- Recording, sampling or configuring what is recorded.
- Editing, deleting or clearing telemetry ([decision](decisions/001-keep-telemetry-read-only.md)).
- Keeping telemetry across a host restart, export to files, alerts and dashboards over time.
- Agents writing telemetry other than the private demonstration.

## Open questions

- Should agents be able to read telemetry at all, and with which operations? See [Agent telemetry](designs/001-agent-telemetry.md) and [story 017](stories/017-read-telemetry-as-an-agent.md).
- Should logs have a stable, host-assigned identifier? None exists today, and without it the window cannot keep a log open reliably across refreshes, link to one, or let an agent read one. See [Known limits](designs/002-telemetry-window.md#known-limits-and-decisions-needed).
- Are the caps of 100 traces and 300 logs right, and should the window page beyond them? See [Known limits](designs/002-telemetry-window.md#known-limits-and-decisions-needed).
- Should the list offer a time range and an app filter, as well as search? See [Known limits](designs/002-telemetry-window.md#known-limits-and-decisions-needed).
- Should search also match trace IDs and attribute values?
- Should a trace's logs be filterable by severity ([story 018](stories/018-narrow-a-trace-by-severity.md)), and should that be a Should?
- Should the Render Error probe stay in the product, be developer-only, or keep its confirmation as designed? See [Known limits](designs/002-telemetry-window.md#known-limits-and-decisions-needed).
- Should the refresh interval be fixed, visible to the person, or pausable? See [Known limits](designs/002-telemetry-window.md#known-limits-and-decisions-needed).
- Should the host keep telemetry longer than until it restarts, or on request?
- Should Copy Details and the window mask attribute values that look like secrets?
- Should times show in local time, UTC, or both, and should the date appear for older entries?
- Should long call names truncate in the middle (as designed) or wrap? See [Known limits](designs/002-telemetry-window.md#known-limits-and-decisions-needed).
- Should a probe's result appear in the detail column on wide windows as well as in the list column? See [Known limits](designs/002-telemetry-window.md#known-limits-and-decisions-needed).
