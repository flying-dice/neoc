---
type: design
---

# Console: Adapters

## UX mockup

First sketch to settle intent; it is not the prototyped design.

```text
Adapters
 Luau scripts that implement a port. They run on a sandboxed neoc VM on every node and reach only the hosts you grant.

 Name      Port       Grants               Size    Installed   State
 webhook   telemetry  collector.example:443 1.2 KB  3 min ago   [active] [ Deactivate ] [trash]

 Install a telemetry adapter
 [ name ]  [ granted hosts, comma-separated (host:port) ]
 [ Luau source ...................................... ]
 Config (JSON)  read with adapter.config(); exclude_apps keeps a sink's own destination out of its batches
 [ Install and activate ]
```

- With none installed it says app logs go to Postgres and the Logs page.
- An adapter that does not load, or exports nothing, is refused at install with the reason.

## Notes

Needs the prototype stage (see the index Open Questions).

## Related

- Story: [Install a telemetry adapter](../stories/036-install-a-telemetry-adapter.md)
- Story: [See an app's logs and send them elsewhere](../stories/028-see-an-app-s-logs-and-send-them-elsewhere.md)
- Decision: [Telemetry takes Luau adapters only](../decisions/006-telemetry-takes-luau-adapters-only.md)
