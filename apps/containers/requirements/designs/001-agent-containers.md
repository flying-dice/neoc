---
type: design
---

# Agent containers

## API proposal

A proposal for the surface agents use. Ten public operations: five read-only, five that start or stop things (a failure is a `Failure`, below). The window’s own operations (create, edit, remove, prune, pull, build, recipes) are private and refused for agents ([decision](../decisions/001-agents-get-a-safe-slice.md)). Everything is read live from Docker; the only thing stored is the person’s recipes ([decision](../decisions/006-read-everything-live.md)).

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `ContainerSummary` | public | `name`, `image`, `state` (`running`, `paused`, `restarting`, `exited`, `created`), `status` (Docker’s words, such as `Up 3 hours`), `ports: PortSummary[]`, `stack: string \| null` |
| `PortSummary` | public | `host_ip`, `host_port: number \| null`, `container_port: number`, `protocol` (`tcp` or `udp`); duplicates across IPv4 and IPv6 are listed once |
| `ContainerList` | public | `docker_address: string` (empty is this Mac), `docker_version: string`, `containers: ContainerSummary[]` sorted by name |
| `Logs` | public | `text: string`, `truncated: boolean` (true when older lines were left out) |
| `ImageSummary` | public | `id`, `tags: string[]` (empty for a dangling image), `size_bytes`, `created`, `used_by: string[]` (container names, by image id, so an image whose name moved still lists its users) |
| `VolumeSummary` | public | `name`, `driver`, `mountpoint`, `created`, `used_by: string[]` (container names) |
| `NetworkSummary` | public | `name`, `driver`, `subnet`, `builtin: boolean`, `used_by: string[]` (container names) |
| `Failure` | public | `message: string` (one plain sentence), `changed: string[]` (containers already changed when a stack operation stopped; empty otherwise) |
| `Recipe` | private | `tag` (unique), `dockerfile`, `built_image`, `built_at`, `last_failure` |
| `ContainerSpec` | private | The form’s values: image, name, command, entrypoint, environment, ports, mounts, network, restart policy and retries, labels, working folder, user, host name |

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `list_containers` | public | `{ stack? }` | `ContainerList` | no |
| `container_logs` | public | `{ container, lines? }` (1 to 2000, default 200) | `Logs` | no |
| `list_images` | public | none | `{ images: ImageSummary[] }` | no |
| `list_volumes` | public | none | `{ volumes: VolumeSummary[] }` | no |
| `list_networks` | public | none | `{ networks: NetworkSummary[] }` | no |
| `start_container` | public | `{ container }` (a paused container is resumed) | `ContainerSummary` after the change | yes |
| `stop_container` | public | `{ container }` (waits 10 seconds, then Docker stops it forcibly) | `ContainerSummary` | yes |
| `restart_container` | public | `{ container }` (a stopped container is started) | `ContainerSummary` | yes |
| `start_stack` | public | `{ stack }` (dependency order, from the stack’s own declared dependencies; name order where none) | `ContainerSummary[]` | yes |
| `stop_stack` | public | `{ stack }` (reverse order) | `ContainerSummary[]` | yes |
| `restart_stack` | not offered | see [Restart a stack as an agent](../stories/024-agents-restart-a-stack.md) | | |
| `_create_container`, `_recreate_container`, `_remove_container` | private | `ContainerSpec` or `{ container, force, anonymous_volumes }` | `ContainerSummary` or nothing | yes |
| `_remove_stack` | private | `{ stack }` | nothing | yes |
| `_pull_image`, `_remove_image`, `_prune_images` | private | `{ tag }`, `{ image, force }`, none | progress, nothing, `{ freed_bytes }` | yes |
| `_create_volume`, `_remove_volume`, `_prune_volumes` | private | `{ name?, driver?, labels? }`, `{ name }`, none | `VolumeSummary`, nothing, `{ removed: string[] }` | yes |
| `_create_network`, `_remove_network` | private | `{ name, driver?, subnet?, gateway?, internal?, attachable?, labels? }`, `{ name }` | `NetworkSummary`, nothing | yes |
| `_recipes`, `_save_recipe`, `_build_recipe`, `_remove_recipe` | private | recipe operations | `Recipe[]`, progress | yes |
| `_connect` | private | `{ address }` (empty is this Mac) | nothing | yes (the chosen Docker is kept) |

### Events

| Event | Visibility | Meaning |
| --- | --- | --- |
| `docker.changed` | private | Docker reported a container, image, volume or network event (including a change made in a terminal or by an agent). Open windows refresh; events arriving together are batched over about 0.3 seconds. |
| `docker.reachable` / `docker.unreachable` | private | The window enters or leaves the unreachable state. |

### Examples (proposals)

```json
// list_containers { "stack": "shop" }
{ "docker_version": "27.3.1",
  "containers": [
    { "name": "shop-web-1", "image": "nginx:1.27", "state": "running", "status": "Up 3 hours",
      "ports": [ { "host_ip": "0.0.0.0", "host_port": 8080, "container_port": 80, "protocol": "tcp" } ], "stack": "shop" } ] }

// container_logs { "container": "shop-web-1", "lines": 3 }
{ "text": "172.18.0.1 - - [30/Nov/2026:09:12:09] \"GET /api/items HTTP/1.1\" 502 150\n…", "truncated": true }

// stop_container { "container": "shop-web-1" } -> ContainerSummary with state "exited"

// container_logs { "container": "nope" } -> error
"There is no container named nope."

// start_container { "container": "redis-dev" } when a host port is taken -> error
"Bind for 0.0.0.0:8080 failed: port is already allocated."

// any operation while Docker is unreachable -> error
"Docker isn’t running, or its socket can’t be found."

// start_stack { "stack": "shop" } when a port is taken -> Failure
{ "message": "Couldn’t start “shop-api-1”: Bind for 0.0.0.0:3000 failed: port is already allocated.", "changed": ["shop-db-1", "shop-cache-1"] }
```

### Edge cases

- `lines` outside 1 to 2000 is refused with a sentence naming the range. `truncated` is true when Docker held more lines than were returned.
- `start_container` on a running container, and `stop_container` on a stopped one, succeed and change nothing.
- `start_stack` and `stop_stack` stop at the first refusal and fail with a `Failure`: the sentence names the container Docker refused and carries Docker’s words, and `changed` lists the containers already changed.
- `container` and `stack` are matched exactly by name; an id or a prefix of a name is not accepted, so an agent never acts on a different container than it named.
- Agents act on the Docker the window is using (`docker_address` says which). Whether an agent may act on a remote Docker is an open question in the [index](../index.md#open-questions).
- A stack with no containers fails with “There is no stack named <name>.”.
- Every failure is a `Failure`: Docker unreachable, the container or stack is gone, or the name of what was being done followed by Docker’s own words.
- Environment values are never returned by any public operation, so a secret in a container’s environment is not passed to an agent ([decision](../decisions/010-environment-values-hidden-until-shown.md)). Logs are different: they are the container’s own output and can contain secrets, so `container_logs` hands that text to the agent as it is. That is a known exposure, accepted because reading logs is what an agent is for here, and recorded as an open question.
- After an agent changes something, open windows show the change without a refresh.
- A private operation called by an agent is refused with “That is for the person to do in the Containers window.”.

### Rationale

Listing is read-only and small so an agent can scan it; logs are read by container so an agent fetches only what it needs. Starting, stopping and restarting are reversible and are what restoring a service takes. Everything that deletes or spends is private. See [Agents get a safe slice](../decisions/001-agents-get-a-safe-slice.md). The omission of container details and of `restart_stack` is a gap carried as an open question in the [index](../index.md#open-questions).

## Related

- Story: [Observe as an agent](../stories/021-observe-as-an-agent.md)
- Story: [Start, stop and restart as an agent](../stories/022-control-as-an-agent.md)
- Story: [Restart a stack as an agent](../stories/024-agents-restart-a-stack.md)
- Decision: [Agents get a safe slice](../decisions/001-agents-get-a-safe-slice.md)
- Decision: [Read everything live](../decisions/006-read-everything-live.md)
- Decision: [Environment values are hidden until shown](../decisions/010-environment-values-hidden-until-shown.md)
