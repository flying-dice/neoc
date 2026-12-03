---
type: design
---

# Agent DNS

## API proposal

A proposal for the surface agents use. Three public operations: one read, two that change names. Everything the window alone does (the switch, the settings, the log, the Docker choice) is private. These are proposals; the names and shapes are for the product owner to confirm.

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `ServerState` | public | `enabled: boolean` (the person wants it on), `state: "running" \| "stopped" \| "restarting" \| "absent"`, `current: boolean` (the container was made from the present names and settings; false right after a change, until the server is made again), `docker: "reachable" \| "unreachable"`, `port: number`, `problem: string \| null` (Docker's words when it refused, or "Docker cannot be reached.", otherwise null) |
| `NameRecord` | public | `name: string` (lower case, no trailing dot), `address: string` (IPv4, or IPv6 in its shortest form), `subdomains: boolean` (also answers for every name under `name`) |
| `Settings` | private | `port`, `upstreams: string[]` (at most 8), `logQueries: boolean`, `dockerHost: string` (empty is this machine) |
| `Overview` | private | `ServerState`, `Settings` |

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `list_records` | public | none | `{ server: ServerState, upstreams: string[], records: NameRecord[] }`, records sorted by name then address | no |
| `add_record` | public | `{ name, address, subdomains? }` (`subdomains` defaults to false) | `{ record: NameRecord, server: ServerState }` (the stored, normalised record) | yes |
| `remove_record` | public | `{ name, address? }` | `{ removed: number, server: ServerState }` | yes |
| `_overview` | private | none | `Overview` | no |
| `_set_enabled` | private | `{ enabled }` | `Overview` | yes |
| `_retry` | private | none | `Overview` | yes |
| `_save_settings` | private | `{ port?, upstreams?, logQueries? }` | `Overview` | yes |
| `_connect` | private | `{ host }` (empty is this machine) | `Overview` | yes |
| `_logs` | private | `{ tail }` | `string[]` | no |

Agents are refused the private methods. `list_records` is marked read-only so a host can offer it without asking.

### Events

| Event | Visibility | Sent when |
| --- | --- | --- |
| `changed` | public | The server's container changed (it stopped, crashed or restarted), or any name or setting changed, by an agent, a window or the person. Windows re-read; agents may use it to refresh a cached list. |
| `host:reconnected` | private | The app reconnected to the host; the window reloads. |

### Examples (proposals)

```json
// list_records
{ "server": { "enabled": true, "state": "running", "current": true, "docker": "reachable", "port": 53, "problem": null },
  "upstreams": ["1.1.1.1", "1.0.0.1"],
  "records": [ { "name": "nas.home", "address": "192.168.1.10", "subdomains": false },
               { "name": "plex.home", "address": "192.168.1.12", "subdomains": false },
               { "name": "plex.home", "address": "fd00::12", "subdomains": false } ] }

// add_record { "name": "Pi.Home.", "address": "192.168.1.20", "subdomains": true }
{ "record": { "name": "pi.home", "address": "192.168.1.20", "subdomains": true },
  "server": { "enabled": true, "state": "running", "current": false, "docker": "reachable", "port": 53, "problem": null } }

// remove_record { "name": "plex.home" }                       removes both addresses
{ "removed": 2, "server": { ... } }
// remove_record { "name": "plex.home", "address": "fd00::12" }  removes one
{ "removed": 1, "server": { ... } }
```

### Errors (proposals)

Plain sentences, not codes. The same sentences the window shows, except that an agent has no field to point at, so they name the text.

| When | Sentence |
| --- | --- |
| Name blank | The name is blank. |
| Address blank | The address is blank. |
| Name is an IPv4 or IPv6 address | The name is an address: it goes in the address field. |
| Name too long | A name is 253 characters at most. |
| Name has other characters | Only letters, digits, hyphens and dots, like nas.home. |
| Name has an empty part | There is nothing between two of its dots. |
| A part is over 63 characters | A part between dots is 63 characters at most. |
| A part starts or ends with a hyphen | A part does not start or end with a hyphen. |
| Address is not an IP address | 999.1.1.1 is not an IP address, like 192.168.1.10 or fd00::10. |
| The pair exists | nas.home has the address 192.168.1.10 already. |
| 500 records held | There can be 500 records at most. |
| Nothing to remove | There is no such record. |

### Edge cases

- Name and address are normalised (see [Names are stored in one form](../decisions/004-names-are-stored-in-one-form.md)) before they are checked, so `Pi.Home.` and `pi.home` are one record, and so are `fd00::12` and `fd00:0:0:0:0:0:0:12`. `remove_record` normalises its input the same way.
- An agent checks `server.current` and `server.docker` to learn whether its change is being answered yet: after a change `current` is false until the server is made again (see [Every change remakes the server](../decisions/012-every-change-remakes-the-server.md)).
- `add_record` works with the server off or Docker unreachable: the record is kept, and a running server is made again to answer for it.
- A Docker refusal never makes `add_record` or `remove_record` fail; it shows in `server.problem`.
- `remove_record` with a name only removes every address of the name; matching ignores case.
- A window open on a record an agent removed returns to its list.

### Rationale

One call lists everything an agent needs to check the network, so it does not need several. Adding and removing are by name, matching what the person sees. The server's switch, resolvers and log stay with the person: see [Agents manage names only](../decisions/001-agents-manage-names-only.md).

## Related

- Story: [List names as an agent](../stories/011-list-names-as-an-agent.md)
- Story: [Add a name as an agent](../stories/012-add-a-name-as-an-agent.md)
- Story: [Remove a name as an agent](../stories/013-remove-a-name-as-an-agent.md)
- Story: [See changes made elsewhere](../stories/015-see-changes-made-elsewhere.md)
- Decision: [Agents manage names only](../decisions/001-agents-manage-names-only.md)
- Decision: [Names are stored in one form](../decisions/004-names-are-stored-in-one-form.md)
- Decision: [Every change remakes the server](../decisions/012-every-change-remakes-the-server.md)
