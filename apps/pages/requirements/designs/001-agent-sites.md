---
type: design
---

# Agent sites

## API proposal

A proposal for the surface agents use: three public operations. The window's own operations (turning a site on or off, editing a site, the shared port, the log, the Docker connection) are private. Not a schema, a catalogue of the intended behaviour.

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `Site` | public | `id: number` (never reused), `served: boolean` (on, folder present, and the server is running with current settings), `name: string` (at most 80), `folder: string` (absolute, at most 1024), `port: number` (1 to 65535, `0` means none), `hostnames: string[]` (lowercase, sorted, at most 20), `enabled: boolean`, `problem: string \| null` (set when the site is on and its folder is missing or is a file) |
| `Server` | public | `state: "absent" \| "running" \| "rebuilding" \| "restarting" \| "stopped"`, `sharedPort: number`, `problem: string \| null` (Docker's reason, or a fallback sentence) |
| `StoredSite` | private | `id` (never reused), plus every `Site` field except `problem` |
| `Settings` | private | `sharedPort`, `docker: "this-machine" \| address` |

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `list_sites` | public | none | `{ server: Server, sites: Site[] }`, sites sorted by name ignoring case | no |
| `add_site` | public | `{ name, folder, port?, hostnames? }` (port `0` or omitted means none) | `{ added: true, id: number, server: Server }` | yes |
| `remove_site` | public | `{ id }` or `{ name }` | `{ removed: number, server: Server }` | yes |
| `_set_enabled` | private | `{ id, enabled }` | stored sites | yes |
| `_update_site` | private | `{ id, name, folder, port, hostnames }` | stored sites | yes |
| `_set_shared_port` | private | `{ port }` | settings | yes |
| `_connect_docker` | private | `{ address }` or none for this machine | settings | yes |
| `_log` | private | none | `string[]` (the end of the server's log) | no |

Private operations are refused for agents; only the window may call them ([Agents list, add and remove sites, and nothing more](../decisions/001-agents-list-add-and-remove-only.md)).

### Events

| Event | Visibility | When |
| --- | --- | --- |
| `server_changed` | private | The server's state or the sites changed; the window refreshes on it and does not poll, except for the log. |

### Examples (proposals)

```json
// list_sites
{ "server": { "state": "running", "sharedPort": 80, "problem": null },
  "sites": [ { "name": "Blog", "folder": "/Users/me/Sites/blog", "port": 8081, "hostnames": ["blog.home"], "enabled": true, "served": true, "id": 1, "problem": null } ] }

// add_site { "name": "Notes", "folder": "/Users/me/Sites/notes", "port": 8085 }
{ "added": true, "id": 12, "server": { "state": "running", "sharedPort": 80, "problem": null } }

// add_site while Docker is unreachable: the site is still added
{ "added": true, "id": 12, "server": { "state": "absent", "sharedPort": 80, "problem": "Docker is not reachable." } }

// remove_site { "name": "Notes" }
{ "removed": 1, "server": { "state": "absent", "sharedPort": 80, "problem": null } }
```

### Errors (proposals)

Plain sentences, not codes; the same words as the window's form.

| Call | Cause | Message |
| --- | --- | --- |
| `add_site` | blank name | "Give the site a name." |
| `add_site` | blank folder | "Give the full path of the folder." |
| `add_site` | neither port nor hostnames | "A site needs a port, a hostname, or both." |
| `add_site` | port outside 1 to 65535 | "The port is a number from 1 to 65535, like 8081." |
| `add_site` | folder not absolute | "Use the full path of a folder, like /Users/me/Sites/blog." |
| `add_site` | folder is `/` | "Choose a folder, not the root of the disk." |
| `add_site` | folder missing, on this machine's Docker | "The folder is not there." / "That is a file, not a folder." |
| `add_site` | port equals the shared port | "Port 80 is the port for hostnames. Choose another." |
| `add_site` | port belongs to another site | "Port 8081 is the own port of Blog." |
| `add_site` | hostname belongs to another site | "blog.home belongs to Blog already." |
| `add_site` | bad hostname | "“notes_home” is not a hostname. Use letters, digits, hyphens and dots, like blog.home." |
| `add_site` | limits (name 80, folder 1024, 20 hostnames, hostname 253 with parts up to 63, 100 sites) | a sentence naming the limit |
| `remove_site` | no site with that name | "There is no such site." |

### Edge cases

- `list_sites` never fails because of Docker; the problem is in `server.problem` ([Agents get a site that is on, and Docker problems are reported, not raised](../decisions/009-agents-get-a-site-that-is-on.md)).
- `add_site` returns when the site is saved, before the server has been rebuilt. The site is served when a later `list_sites` shows its `served` as true; `server.state` is `rebuilding` meanwhile. A call that promises "served a moment later" would be a promise the server may not keep.
- Hostnames are lowercased, de-duplicated, sorted and stripped of a trailing dot; folders lose trailing slashes.
- The window removes by `id`, so it never removes a namesake; an agent may remove by `id` too, which is the safe form.
- While the server is being rebuilt the window blocks every further change. An agent's call during a rebuild is accepted and the server is rebuilt once more afterwards (a proposal; see the index).
- Names need not be unique. `remove_site` matches the exact name and removes every site that has it, and `removed` says how many (an open question, see the index).
- `remove_site` never touches the folder.
- Folder checks run only when Docker is this machine's; on another Docker the path is taken as given ([Ask about folders only on this machine's Docker](../decisions/007-ask-about-folders-only-on-this-machines-docker.md)).

### Rationale

Agents publish and unpublish; everything else changes what the person's network can reach and stays in the window. `add_site` returns the server so the agent can see at once whether it will be served. The addresses are not returned because the machine's name belongs to the host, not to Pages (an open question).

## Related

- Story: [List sites as an agent](../stories/016-list-sites-as-an-agent.md)
- Story: [Add a site as an agent](../stories/017-add-a-site-as-an-agent.md)
- Story: [Remove a site as an agent](../stories/018-remove-a-site-as-an-agent.md)
- Decision: [Agents list, add and remove sites, and nothing more](../decisions/001-agents-list-add-and-remove-only.md)
- Decision: [Agents get a site that is on, and Docker problems are reported, not raised](../decisions/009-agents-get-a-site-that-is-on.md)
- Decision: [Ask about folders only on this machine's Docker](../decisions/007-ask-about-folders-only-on-this-machines-docker.md)
