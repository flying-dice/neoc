---
type: design
---

# Agent services

## API proposal

A proposal for the surface agents use. One public operation, read-only. The window's operations are private and refused to agents.

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `ServiceSummary` | public | `label: string`, `description: string` (empty when none), `state: ServiceState`, `autostart: boolean \| null` (null when the manager did not report it), `program: string` |
| `ServiceState` | public | `running`, `stopped`, `failed`, `starting`, `stopping`, `paused`, `unknown` |
| `ServiceList` | public | `manager: string \| null` (`systemd`, `launchd`, `windows`; null when there is none), `problem: string` (empty unless there is no manager), `services: ServiceSummary[]` |
| `Service` | private | everything in `ServiceSummary` plus `stateDetail`, `args`, `workingDirectory`, `environment[]`, `restart`, `restartDelaySecs`, `user`, `path` |
| `Manager` | private | `available`, `problem`, `kind`, `canInstall`, `canConfigure`, `reported` (which fields it reports) |
| `Outcome` | private | `status: done \| denied \| failed \| unsupported \| invalid \| missing`, `message`, and the refreshed overview |

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `list_services` | public | `{ state?, limit? }` | `ServiceList`, in natural order by label, ignoring case; at most `limit` services (default 200), with `truncated: true` when more exist | no |
| `_overview` | private | none | `{ manager, services: Service[] }` | no |
| `_start` / `_stop` / `_restart` | private | `{ label }` | `Outcome` | yes |
| `_configure` | private | `{ label, autostart?, description?, restart? }`; only the fields given change | `Outcome` | yes |
| `_register` | private | `{ label, program, args?, description?, workingDirectory?, autostart?, environment?, restart?, restartDelaySecs? }`; creates the service, does not start it | `Outcome` | yes |
| `_unregister` | private | `{ label }` | `Outcome` | yes |

Failures of private operations are statuses in the `Outcome`, never thrown errors, so the window can show the sentence and the refreshed list together ([A refused change leaves the service as it was](../decisions/004-a-refused-change-leaves-the-service-as-it-was.md)).

### Events

| Event | Visibility | Meaning |
| --- | --- | --- |
| `changed` | private | The host saw the machine's services change; the window reloads |
| `host:reconnected` | private | The host came back; the window reloads |

Agents receive no events.

### Examples (proposals)

```json
// list_services { }
{ "manager": "systemd", "services": [
  { "label": "backup-sync", "description": "Copy the nightly backup to the second disk", "state": "failed", "autostart": true, "program": "/usr/local/bin/backup-sync" },
  { "label": "nginx", "description": "Web server and reverse proxy", "state": "running", "autostart": true, "program": "/usr/sbin/nginx" } ] }

// list_services { "state": "failed" }  -> only backup-sync

// list_services on a machine with no usable service manager -> an answer, not an error
{ "manager": null, "problem": "This machine has no service manager the app can use.", "services": [] }
```

### Edge cases

- `state` is one of the seven states; any other value is an error that names the allowed ones.
- `autostart` is `null`, not `false`, when the manager did not report it, so an agent does not say a service is manual when it is merely unknown.
- Arguments, environment and definition file paths are left out on purpose: they can hold secrets and an agent does not need them to answer “what is running”. `program` is kept because it says what the service is; on some managers it can include arguments, so whether to trim it to the executable is an open question.
- `state: running` matches only running services, unlike the window's Running filter, which also lists starting ones; an agent that wants both asks twice or reads the state of each.
- Private operations are refused for agents; only the window may call them.
- Errors are plain sentences, not codes.

### Rationale

Listing is small so an agent can scan it; the summary carries what is needed to answer “what is running, and is it healthy”. See [Keep agent access read-only](../decisions/001-keep-agent-access-read-only.md).

## Related

- Story: [List services as an agent](../stories/013-list-services-as-an-agent.md)
- Decision: [Keep agent access read-only](../decisions/001-keep-agent-access-read-only.md)
