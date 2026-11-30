---
type: requirements-index
status: "DRAFT"
---

# Pages product requirements

Pages lets a person serve folders of static files as websites on their own network, without setting up a web server, and lets agents publish and unpublish a folder.

## Objective

Let a person say "serve this folder" and trust that it is served, and see plainly when it is not. Let an agent publish what it produced and take it down again.

## Context

A site is a folder with an `index.html`, a name, and a way to reach it: its own port, one or more hostnames, or both. Pages runs one web server in one container that it creates and manages in Docker, and rebuilds whenever the sites change. People use the Pages window; agents use three operations.

Grounded in a research pass over the current app, supplied as a brief (it described what the app does today, not what it should do). Where an item in this vault differs from today's behaviour it is a product choice, recorded in a decision or an open question; a difference is not a defect. The design was made from the vault and the styleguide, not from the shipped app.

## Stories

- [See what the server is doing](stories/001-see-what-the-server-is-doing.md)
- [Browse sites](stories/002-browse-sites.md)
- [Open a site's address](stories/003-open-a-sites-address.md)
- [Add a site](stories/004-add-a-site.md)
- [Edit a site](stories/005-edit-a-site.md)
- [Turn a site on or off](stories/006-turn-a-site-on-or-off.md)
- [Remove a site](stories/007-remove-a-site.md)
- [Keep or discard unsaved changes](stories/008-keep-or-discard-unsaved-changes.md)
- [Fix a server that is not serving](stories/009-fix-a-server-that-is-not-serving.md)
- [Know when a folder is missing](stories/010-know-when-a-folder-is-missing.md)
- [Set the port for hostnames](stories/011-set-the-port-for-hostnames.md)
- [Choose which Docker](stories/012-choose-which-docker.md)
- [Read the server's log](stories/013-read-the-servers-log.md)
- [Find a site](stories/014-find-a-site.md)
- [Recover from a failed load](stories/015-recover-from-a-failed-load.md)
- [List sites as an agent](stories/016-list-sites-as-an-agent.md)
- [Add a site as an agent](stories/017-add-a-site-as-an-agent.md)
- [Remove a site as an agent](stories/018-remove-a-site-as-an-agent.md)

## Designs

- [Agent sites](designs/001-agent-sites.md) (API proposal)
- [Pages window](designs/002-pages-window.md) (UI; Swift prototype in [prototype/Pages.swift](prototype/Pages.swift))

## Decisions

- [Agents list, add and remove sites, and nothing more](decisions/001-agents-list-add-and-remove-only.md)
- [Every change rebuilds the server; no site on means no server](decisions/002-every-change-rebuilds-the-server.md)
- [One shared port for hostnames](decisions/003-one-shared-port-for-hostnames.md)
- [A site needs a port, a hostname or both](decisions/004-a-site-needs-a-port-a-hostname-or-both.md)
- [Sidebar, sites and one site: three columns that collapse to a stack](decisions/005-sidebar-sites-and-one-site.md)
- [Say what is wrong, and offer one way to try again](decisions/006-say-what-is-wrong-and-offer-try-again.md)
- [Ask about folders only on this machine's Docker](decisions/007-ask-about-folders-only-on-this-machines-docker.md)
- [Removing a site asks first and never touches its folder](decisions/008-removing-a-site-asks-first.md)
- [Agents get a site that is on, and Docker problems are reported, not raised](decisions/009-agents-get-a-site-that-is-on.md)
- [Settings change only when saved](decisions/010-settings-change-only-when-saved.md)
- [Field errors sit under the form, with the field marked](decisions/011-field-errors-sit-under-the-form.md)
- [Docker being unreachable never hides a person's sites](decisions/012-docker-unreachable-never-hides-sites.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. A screen reader hears each site's name and whether it is on, the server's status label, each field error as the field's description, and the result of a change. Status is never colour alone. Every control is at least 44 by 44 points.
- **Responsive layout.** Three columns from 900 points wide; two with a sidebar button from 700; a stack of full-width screens below that. Every function stays available at every width, down to 360 by 420.
- **Reliability.** Sites are kept when Docker is unavailable, when the server fails and when the last site is switched off. A refused or failed change never loses what was typed.
- **Responsiveness.** The window shows a change in the server (a spinner while it is rebuilt, then the result) without the person asking, and does not poll except for the log.
- **Limits.** At most 100 sites; name 80 characters; folder 1024; at most 20 hostnames per site, each at most 253 characters with parts up to 63. Each limit holds identically in the window and for agents.
- **Safety.** Removing a site never changes its folder. Pages only reads a folder; it does not write to it.
- **Privacy and exposure.** Sites are served over plain HTTP to whoever can reach the machine's ports. Whether the window should say so is undecided (see Open questions); until then the design does not.

## Out of Scope

- TLS, authentication or any access control, redirects, custom headers, and server-side code.
- Making hostnames resolve to this machine; Pages serves them and does nothing about DNS.
- Editing site files, uploading, and building the site.
- Agents turning sites on or off, editing sites, changing the shared port, reading the log or connecting to another Docker.
- Several servers, and per-site log files.

## Open questions

- Should names be unique, and should `remove_site` refuse when several sites share the name instead of removing them all? See [Agent sites](designs/001-agent-sites.md#edge-cases).
- Should an agent be able to turn a site on or off, edit one, or read the log? See [Agents list, add and remove sites, and nothing more](decisions/001-agents-list-add-and-remove-only.md).
- Should `add_site` return the addresses it will be reached at, or wait until the server serves the site? See [Agent sites](designs/001-agent-sites.md#edge-cases).
- Hostnames must resolve to this machine, and the app does nothing about it. Should it say so, or offer to add records to the DNS app? See [Known limits](designs/002-pages-window.md#known-limits-and-decisions-needed).
- Plain HTTP and no access control: should the window warn that every site is readable by anyone who can reach the port? See [Known limits](designs/002-pages-window.md#known-limits-and-decisions-needed).
- Changes made while Docker is unreachable are kept and applied when the person chooses Try Again or connects; should Pages also notice Docker returning by itself (which needs a check on a timer, against the no-polling requirement)? See [Docker being unreachable never hides a person's sites](decisions/012-docker-unreachable-never-hides-sites.md).
- On another Docker the folder is not checked, so a wrong path shows only as an empty site. Is that acceptable? See [Ask about folders only on this machine's Docker](decisions/007-ask-about-folders-only-on-this-machines-docker.md).
- Is the sidebar and sites layout better than three tabs for this app, and should Settings and Log stay as sections? See [Sidebar, sites and one site](decisions/005-sidebar-sites-and-one-site.md).
- Is a confirmation before Remove Site wanted, or is the button enough? See [Removing a site asks first and never touches its folder](decisions/008-removing-a-site-asks-first.md).
- Should the window show the machine's own name (used in own-port addresses), and where does it come from? See [Known limits](designs/002-pages-window.md#known-limits-and-decisions-needed).
- Are the limits in the Non-functional requirements right, in particular 100 sites and 20 hostnames per site?
- The server is rebuilt on every change, which briefly interrupts every site. Is that acceptable, or should a change that affects one site avoid it? See [Every change rebuilds the server](decisions/002-every-change-rebuilds-the-server.md).
- While the server is rebuilt every change is blocked and the window says why only through the status; should changes instead be queued, and what should an agent's call get during a rebuild? See [Agent sites](designs/001-agent-sites.md#edge-cases).
- A failed load still shows the last known sites and status; should the status read as unknown? See [Known limits](designs/002-pages-window.md#known-limits-and-decisions-needed).
- The off switch's track is faint (1.27:1 light, 1.52:1 dark against the row). See [Known limits](designs/002-pages-window.md#known-limits-and-decisions-needed).
