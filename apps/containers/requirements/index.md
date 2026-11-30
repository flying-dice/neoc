---
type: requirements-index
status: "DRAFT"
---

# Containers product requirements

Containers gives a person running Docker, on this Mac or on another host, a native-feeling window to see and manage containers, Compose stacks, images, volumes and networks, and to keep a few image recipes. Agents get a deliberately safe slice of the same: observe, read logs, start, stop and restart.

## Objective

Let a person see what Docker is running and change it with confidence, in a few taps, and let an agent look at it and restore a service without being able to destroy anything.

## Context

Docker holds all the state; the window reads it live and keeps only the person’s image recipes and which Docker to talk to. People use the Containers window; agents use ten operations. The window must work when Docker is not running, when Docker refuses something, and when something else changes Docker underneath it.

Grounded in the user’s brief and a read of the current app, done at the user’s request. The vault describes the intended product: where a story differs from today’s behaviour it is a product choice, and a questionable current behaviour is recorded as an open question, not copied.

## Stories

- [Browse containers](stories/001-browse-containers.md)
- [Find a container](stories/002-find-a-container.md)
- [Read logs](stories/003-read-logs.md)
- [Inspect a container](stories/004-inspect-a-container.md)
- [Start, stop and restart a container](stories/005-start-stop-restart.md)
- [Manage a stack](stories/006-manage-a-stack.md)
- [Create a container](stories/007-create-a-container.md)
- [Edit a container](stories/008-edit-a-container.md)
- [Duplicate a container](stories/009-duplicate-a-container.md)
- [Remove a container](stories/010-remove-a-container.md)
- [Validate the container form](stories/011-validate-the-container-form.md)
- [Browse and pull images](stories/012-browse-and-pull-images.md)
- [Remove and prune images](stories/013-remove-and-prune-images.md)
- [Build images from recipes](stories/014-build-from-recipes.md)
- [Manage volumes](stories/015-manage-volumes.md)
- [Manage networks](stories/016-manage-networks.md)
- [Recover when Docker is unreachable](stories/017-docker-unreachable.md)
- [Choose another Docker](stories/018-choose-another-docker.md)
- [See why something failed](stories/019-see-failures.md)
- [Stay current with Docker](stories/020-stay-current.md)
- [Observe as an agent](stories/021-observe-as-an-agent.md)
- [Start, stop and restart as an agent](stories/022-control-as-an-agent.md)
- [Cancel a pull or a build](stories/023-cancel-a-pull-or-a-build.md) (Could have)
- [Restart a stack as an agent](stories/024-agents-restart-a-stack.md) (Could have)

## Designs

- [Agent containers](designs/001-agent-containers.md) (API proposal)
- [Containers window](designs/002-containers-window.md) (UI; Swift prototype in [prototype/Containers.swift](prototype/Containers.swift))

## Decisions

- [Agents get a safe slice: observe, read logs, start, stop and restart](decisions/001-agents-get-a-safe-slice.md)
- [Unreachable Docker is a state, not an error](decisions/002-unreachable-docker-is-a-state.md)
- [Edit recreates the container, and says what that costs](decisions/003-edit-recreates-and-warns.md)
- [Destructive actions ask once](decisions/004-confirm-destructive-actions-once.md)
- [Sidebar, list and inspector, collapsing to a stack](decisions/005-sidebar-list-inspector-that-collapses.md)
- [Read everything live; keep only recipes](decisions/006-read-everything-live.md)
- [Removing a recipe keeps its images](decisions/007-removing-a-recipe-keeps-its-images.md)
- [Field errors beside the field; Docker refusals in a banner](decisions/008-field-errors-beside-the-field.md)
- [Start and stop from the row, without asking](decisions/009-start-and-stop-from-the-row.md)
- [Environment values are hidden until shown](decisions/010-environment-values-hidden-until-shown.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. Screen reader users hear each container’s name, image, state and status, each field’s error, and the result of start, stop, remove and prune. State is never shown by colour alone. Every control is at least 44 by 44 points.
- **Responsive layout.** Three columns from 900 points wide, two with a sidebar button from 700, a stack of full-width columns below that. Every function stays available at every width down to 360 by 420, except the row switch, which moves into the inspector below 700 ([decision](decisions/009-start-and-stop-from-the-row.md)).
- **Freshness.** A change made outside the window shows in the lists and the open inspector within about one second, and changes arriving together are applied together. Logs of a running container refresh at least every 2 seconds.
- **Reliability.** A container that cannot be created and started is not left behind. A failed edit restores the old container. A refusal never loses what was typed in the form.
- **Safety.** Agents cannot create, edit, remove, prune, pull or build. Environment values are hidden until the person asks and are never given to agents.
- **Failure.** Docker being unreachable is a screen with a way out, never an empty window. Docker’s own words are shown for its refusals, and can be copied.
- **Contrast.** Text is at least 4.5 to 1 and state glyphs, switches and icons at least 3 to 1, in light and dark.

## Out of Scope

- Compose file editing, creating a stack, and per-container resource limits.
- Terminal or exec inside a container, file copy in or out, and image build context or build arguments.
- Registries and logins, image search, and image history or layers.
- Agents creating, editing, removing, pruning, pulling or building.
- Metrics, charts and notifications.

## Open questions

- Should agents be able to restart a stack, read a container’s details, or remove a stack? Today they cannot. See [Agent containers](designs/001-agent-containers.md) and [Restart a stack as an agent](stories/024-agents-restart-a-stack.md).
- Can the edit warning say what would actually be lost (a preview of data outside volumes), or only that something might be? See [Edit recreates and warns](decisions/003-edit-recreates-and-warns.md).
- Should a pull or a build be cancellable, and where does Cancel live? See [Cancel a pull or a build](stories/023-cancel-a-pull-or-a-build.md).
- Should a recipe carry a build folder and build arguments? Today it is an image name and a Dockerfile only.
- Should pull also be offered from the New Container form, and from any list, not only the image list? See [Known limits](designs/002-containers-window.md#known-limits-and-decisions-needed).
- What is the right limit for logs: the last 200 lines polled every 2 seconds, or a live stream with a longer scrollback? See [Known limits](designs/002-containers-window.md#known-limits-and-decisions-needed).
- Should a volume’s name be optional in every entry point? The form lets Docker choose, but one operation today demands a name.
- How is Start and Stop reached in a narrow window where rows have no switch: a swipe action, a long-press menu, or only the inspector? See [Known limits](designs/002-containers-window.md#known-limits-and-decisions-needed).
- Should the form’s pickers (network, restart policy, volume) be pull-down menus with the existing networks and volumes listed, and a free-typed volume name allowed? See [Known limits](designs/002-containers-window.md#known-limits-and-decisions-needed).
- Should removing a stopped container with no volumes go straight through, since it asks once like every destructive act? See [Destructive actions ask once](decisions/004-confirm-destructive-actions-once.md).
- Should the container name rule’s 2-character minimum stay (it is Docker’s rule, and the message now states it)? See [Validate the container form](stories/011-validate-the-container-form.md).
- May an agent act on a remote Docker the person has chosen, or only on this Mac’s? See [Agent containers](designs/001-agent-containers.md).
- Logs can carry secrets and `container_logs` passes them to the agent as they are. Is that acceptable, or should obvious secrets be masked? See [Agent containers](designs/001-agent-containers.md).
- The edit form shows one network; a container on several would lose the others on Save. Should the form show all of them, or refuse to edit such a container? See [Edit a container](stories/008-edit-a-container.md).
- A duplicate shares the original’s named volumes. Should the form offer to give the copy fresh volumes? See [Duplicate a container](stories/009-duplicate-a-container.md).
- Should the window show who changed something (the person, an agent, a terminal)? See [Stay current with Docker](stories/020-stay-current.md).
