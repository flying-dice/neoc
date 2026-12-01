---
type: requirements-index
status: "DRAFT"
---

# Services product requirements

Services is where a person sees, starts, stops, configures, registers and removes the background services of the machine VOS runs on, and where agents list them.

## Objective

Let a person see at a glance whether the machine's background services are healthy, and change them safely. Let an agent answer “what is running?”.

## Context

A service is a program the operating system's service manager (systemd, launchd or the Windows service manager) keeps running. Services keeps no list of its own: it shows what the machine reports, including services other programs registered. People use the Services window; agents use one read-only operation.

Grounded in the user's brief (a Services app in the same family as Skills, with a Swift-prototyped design) and one read of the current app, done at the user's request. The vault describes the intended product; where a story differs from today's behaviour it is called out in a decision or open question. The sample services in the design are invented.

## Stories

- [Browse services](stories/001-browse-services.md)
- [Filter by state](stories/002-filter-by-state.md)
- [Find a service](stories/003-find-a-service.md)
- [Read a service](stories/004-read-a-service.md)
- [Start, stop and restart a service](stories/005-start-stop-restart.md)
- [Change a service's settings](stories/006-change-settings.md)
- [Register a service](stories/007-register-a-service.md)
- [Keep or discard an unfinished registration](stories/008-keep-or-discard-a-registration.md)
- [Unregister a service](stories/009-unregister-a-service.md)
- [Understand a refused or failed change](stories/010-understand-a-refusal.md)
- [See changes made elsewhere](stories/011-see-changes-made-elsewhere.md)
- [Recover when nothing loads](stories/012-recover-when-nothing-loads.md)
- [List services as an agent](stories/013-list-services-as-an-agent.md)
- [Use Services in a narrow window](stories/014-use-in-a-narrow-window.md)

## Designs

- [Agent services](designs/001-agent-services.md) (API proposal)
- [Services window](designs/002-services-window.md) (UI; Swift prototype in [prototype/Services.swift](prototype/Services.swift))

## Decisions

- [Keep agent access read-only](decisions/001-keep-agent-access-read-only.md)
- [The operating system is the source of truth](decisions/002-the-operating-system-is-the-source-of-truth.md)
- [Say state in words, not colour alone](decisions/003-say-state-in-words.md)
- [A refused change leaves the service as it was](decisions/004-a-refused-change-leaves-the-service-as-it-was.md)
- [Filters, services, service: three columns that collapse to a stack](decisions/005-filters-services-service-three-columns.md)
- [Registering does not start the service](decisions/006-registering-does-not-start.md)
- [Show settings the manager cannot change](decisions/007-show-settings-the-manager-cannot-change.md)
- [Never raise administrator rights](decisions/008-never-raise-administrator-rights.md)
- [The open service stays listed after a change](decisions/009-the-open-service-stays-listed.md)
- [Edit the description in place](decisions/010-edit-the-description-in-place.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. State is always in words as well as colour. Screen reader users hear each service's name, state and description, field errors, and the result of every change. Focus returns to a sensible control after a form closes or a service is removed.
- **Responsive layout.** Three columns from 900 points wide, two with a filters button from 700, one column with Back buttons below that. Every function stays available down to 360 by 420.
- **Freshness.** The list is no more than five seconds behind the machine, and refreshes at once on a host change or reconnect.
- **Safety.** A refused change leaves the service as it was. The app never raises administrator rights. Typed values survive a refusal.
- **Limits.** Name at most 200 characters; program at most 4,000; description at most 1,000; restart delay a whole number of seconds from 0 to 86,400. Each limit is enforced the same way whichever entry point is used.
- **Honest limits of the machine.** A setting the manager cannot hold or did not report is shown as such, never hidden or guessed.

## Out of Scope

- Reading a service's logs, and editing a service's program, arguments, environment or working directory after it is registered.
- Starting, stopping or registering services as an agent.
- Bulk actions, scheduling, and managing services on another machine.
- Raising administrator rights from inside the app.

## Open questions

- Should the app offer to ask for administrator rights, instead of only explaining a refusal? See [Never raise administrator rights](decisions/008-never-raise-administrator-rights.md).
- Should environment values be masked until a person asks to see them, since they can hold secrets? See [Known limits](designs/002-services-window.md#known-limits-and-decisions-needed).
- Should Stop and Restart ask first when the service is one the machine depends on (a database, remote login)? See [Known limits](designs/002-services-window.md#known-limits-and-decisions-needed).
- Should a person be able to edit a registered service's program, arguments and environment, or only unregister and register again?
- Should a failed service offer its recent log lines, so a person can see why it failed?
- Is five seconds the right freshness, and should the list say when it was last refreshed?
- Is name uniqueness case-sensitive (`Nginx` and `nginx`)? Are dots allowed in a name? (The design allows letters, digits, `.`, `_` and `-`.)
- Should agents also see a service's state detail (“Exited with code 1 at 02:14”), filter by automatic start, or get `program` trimmed to the executable, since on some managers it carries arguments? Should `state: running` include starting? See [Agent services](designs/001-agent-services.md).
- Can a setting the manager can hold but did not report (“Not Available”) be set? See [Known limits](designs/002-services-window.md#known-limits-and-decisions-needed).
- What should a person see while a change takes a long time, and when the list cannot be refreshed after the first load? See [Known limits](designs/002-services-window.md#known-limits-and-decisions-needed).
- Should Unregister require typing the name for a service that is running? See [Known limits](designs/002-services-window.md#known-limits-and-decisions-needed).
- How should a 200-character name read in the list and the detail title? See [Known limits](designs/002-services-window.md#known-limits-and-decisions-needed).
- Should the register form be split into Basic and Advanced, with only Name and Program first? See [Known limits](designs/002-services-window.md#known-limits-and-decisions-needed).
- Should the state word move under the name when the list column is narrower than about 300 pt, to give the name the full width? The prototype keeps it beside the name and truncates the name; the alternative was not designed. See [Known limits](designs/002-services-window.md#known-limits-and-decisions-needed).
