---
type: requirements-index
status: "DRAFT"
---

# DNS product requirements

DNS gives the machines on a home network a name, and chooses who answers for every other name. People run it from a window; agents list, add and remove names.

## Objective

Let a person who runs a home or lab network name their machines, and know at a glance whether the network is being answered. Let an agent keep those names current as machines come and go.

## Context

The product is a small DNS server: the person's own names (a name and an IPv4 or IPv6 address, optionally for everything under the name), and a list of upstream servers that answer everything else. It runs as one container in Docker, which the app makes, keeps and makes again; the names and settings are the app's own and survive the container. There is one person (the owner of the machine) and agents; no accounts or roles.

Grounded in a one-time read of the current app, done at the user's request to learn who uses it and what it does: a plain-language brief of its screens, rules and operations. The vault describes the intended product, not the implementation; where a story differs from today's behaviour (for example search, the three-column layout or the separate saving of each setting) that is a design choice, recorded in a decision or an open question. No user research was done or is claimed.

## Stories

- [See whether the server is answering](stories/001-see-whether-the-server-is-answering.md)
- [Turn the server on and off](stories/002-turn-the-server-on-and-off.md)
- [Browse names](stories/003-browse-names.md)
- [Add a name](stories/004-add-a-name.md)
- [Delete a name](stories/005-delete-a-name.md)
- [Recover when the server is not answering](stories/006-recover-when-the-server-is-not-answering.md)
- [Change the port, upstream servers and logging](stories/007-change-the-port-upstream-servers-and-logging.md)
- [Keep or discard unsaved typing](stories/008-keep-or-discard-unsaved-typing.md)
- [Read the server's log](stories/009-read-the-servers-log.md)
- [Choose which Docker runs the server](stories/010-choose-which-docker-runs-the-server.md)
- [List names as an agent](stories/011-list-names-as-an-agent.md)
- [Add a name as an agent](stories/012-add-a-name-as-an-agent.md)
- [Remove a name as an agent](stories/013-remove-a-name-as-an-agent.md)
- [Find a name](stories/014-find-a-name.md)
- [See changes made elsewhere](stories/015-see-changes-made-elsewhere.md)

## Designs

- [Agent DNS](designs/001-agent-dns.md) (API proposal)
- [DNS window](designs/002-dns-window.md) (UI; Swift prototype in [prototype/Dns.swift](prototype/Dns.swift))

## Decisions

- [Agents manage names only](decisions/001-agents-manage-names-only.md)
- [Names and settings outlive the server](decisions/002-names-and-settings-outlive-the-server.md)
- [A Docker refusal is a state, not an error](decisions/003-a-docker-refusal-is-a-state-not-an-error.md)
- [Names are stored in one form](decisions/004-names-are-stored-in-one-form.md)
- [Only address records](decisions/005-only-address-records.md)
- [Sidebar, list and detail that collapse to a stack](decisions/006-sidebar-list-detail-that-collapses-to-a-stack.md)
- [Names and settings stay editable without Docker](decisions/007-names-and-settings-stay-editable-without-docker.md)
- [Each setting is saved on its own](decisions/008-each-setting-is-saved-on-its-own.md)
- [The switch does not ask, and Delete offers Undo instead of asking](decisions/009-the-switch-and-the-delete-button-do-not-ask.md)
- [An address is changed by deleting and adding](decisions/010-an-address-is-changed-by-deleting-and-adding.md)
- [The product does not promise the order upstream servers are asked](decisions/011-query-order-is-not-promised.md)
- [Every change remakes the server](decisions/012-every-change-remakes-the-server.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. A screen reader hears each name with its address, the server's status sentence, each field's error and the result of add, delete and save. Status is never carried by colour alone.
- **Responsive layout.** Three columns from 900 points wide for Names and Settings, with the sidebar behind a button from 700, and a stack of full-width screens below that. Every function stays available at every width, down to 360 by 420.
- **Reliability.** A refusal from Docker or a failed call never loses what was typed or turns the server off. Names and settings persist across closing and reopening the window, turning the server off, and a Docker outage.
- **Freshness.** A change by an agent, another window or Docker shows in an open window within 2 seconds of the change reaching the app. A change made by the person shows the server as running with older settings until it has been made again.
- **Limits.** A name is at most 253 characters with parts of at most 63; an address at most 45; at most 500 records; at most 8 upstream servers (400 characters of text); a port 1 to 65535. Each limit holds identically whether a person or an agent adds, and an agent's refusal reads like the window's.
- **Content.** Names are letters, digits, hyphens and dots; addresses are IPv4 or IPv6 without a zone. Secrets are not involved.

## Out of Scope

- Record kinds other than an address (CNAME, MX, TXT, reverse lookups), time to live, zones and authoritative domains.
- DHCP, DNSSEC, query statistics beyond the log, bulk import and export, turning a single record off, choosing the server image, running more than one server.
- Agents changing the server's switch, settings, log or Docker.

## Open questions

- Should the product hold more record kinds (a name for another name, text), or a time to live? See [Only address records](decisions/005-only-address-records.md).
- Should turning the server off offer Undo as Delete does? See [The switch does not ask, and Delete offers Undo instead of asking](decisions/009-the-switch-and-the-delete-button-do-not-ask.md).
- Is a brief gap in answers at every change acceptable, or should changes be batched, and how long may the remake take? See [Every change remakes the server](decisions/012-every-change-remakes-the-server.md).
- Does the order of the upstream servers matter to the person? See [The product does not promise the order upstream servers are asked](decisions/011-query-order-is-not-promised.md).
- Should a record be editable in place instead of deleted and added again? See [An address is changed by deleting and adding](decisions/010-an-address-is-changed-by-deleting-and-adding.md).
- Should agents be able to turn the server on and off, change settings or read the log? See [Agents manage names only](decisions/001-agents-manage-names-only.md).
- Are 500 records and 8 upstream servers the right limits for real networks?
- Should a port other than 53, or a port below 1024, warn the person that other machines may not find the server? See [Known limits](designs/002-dns-window.md#known-limits-and-decisions-needed).
- Should the list group a name's several addresses under one row instead of one row each? See [Known limits](designs/002-dns-window.md#known-limits-and-decisions-needed).
- Is it right that Names and Settings stay editable when Docker is unreachable? See [Names and settings stay editable without Docker](decisions/007-names-and-settings-stay-editable-without-docker.md).
- Should the Log have search, a copy button or a pause? See [Known limits](designs/002-dns-window.md#known-limits-and-decisions-needed).
- Should the person be able to try a name ("does nas.home answer?") from the window? Not in any story today. See [Known limits](designs/002-dns-window.md#known-limits-and-decisions-needed).
- Should the sidebar be hideable at wide widths, and should Overview and Log use the third column? See [Known limits](designs/002-dns-window.md#known-limits-and-decisions-needed).
