---
type: design
---

# Console: an app's pages

## UX mockup

First sketch to settle intent; it is not the prototyped design. It reflects the screens as built.

```text
sidebar:  < All projects   notes
          Build     Overview  Code  Deployments  Releases  Environment
          Data      Key-value  SQL
          Activity  Queues  Logs

Overview     notes   live af6e3284 · github acme/apps          [ actions ]
  Try it     [GET v] [/            ] [body ...........]  [ Send ]  -> 200 · node-b · body
  At a glance  modules, crons, queues, tables ...   Resources and exports (owns, shared with)  Resource allowlist
  Endpoints  /apps/notes/   notes.localhost   previews

Code         files tree | editor      [revision label] [ Discard ] [ Deploy ]   (Cmd-S deploys)
             notice: "Deployed, but the app declares modules it has not been granted"  [ Grant requested modules ]
Deployments  [App package file] [Revision label] [Deploy package]
             Revision      Label            Created   [ Preview ] [ Make live ]
Key-value    namespace [default][registry]  prefix [ ... ]   key | value (click for the whole value) | expires
SQL          tables list | statement box (Cmd-Enter runs) | rows, affected, ms
Queues       Pending per queue | Send message (queue, body, delay) | Dead letters + [ Redrive ]   adapter: postgres
Logs         level [all v]  [Pause] [Clear]   time  node  level  message   (newest at the bottom, 2,000 lines)
```

- Pages poll: queues every 2 s, logs every 1.2 s, revisions and releases every 4 s, environment every 10 s.
- Key-value is read-only; SQL runs as the app's own login; Redrive sends every dead letter of the app back.
- The Code page says "Not deployed yet: run `neocloud deploy`" for a draft app.
- The Environment page also shows the history of module changes with who or what made them.

## Notes

Needs the prototype stage (see the index Open Questions).

## Related

- Story: [Manage one app in the console](../stories/032-manage-one-app-in-the-console.md)
- Story: [Review and change an app's modules on the Environment page](../stories/012-review-and-change-an-app-s-modules-on-the-environment-page.md)
- Story: [Run background work from a queue](../stories/023-run-background-work-from-a-queue.md)
- Story: [See an app's logs and send them elsewhere](../stories/028-see-an-app-s-logs-and-send-them-elsewhere.md)
- Decision: [Build the console in Svelte with DarkSpark's look](../decisions/020-build-the-console-in-svelte.md)
