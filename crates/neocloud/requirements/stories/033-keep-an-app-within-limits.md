---
type: story
importance: "Must have"
---

# Keep an app within limits

As an operator, I want each app to run within time and memory budgets, so that one app cannot take down a node.

## Acceptance criteria

- A call over the time budget (10 seconds by default; the compose cluster sets 5) is stopped and answered with an error.
- A VM over its heap budget (64 MiB by default) is stopped without affecting other apps.
- At most 2 VMs per app per node by default.
- Limits are settable by flag or environment variable.
- A request body over 8 MiB is refused with 413, and one revision's Luau and `public/` files over 8 MiB are refused at deploy.

**Status today:** criteria 1, 2, 3, 4, 5 met.

Evidence from the code: (1) `time budget exceeded (<n> ms)` answers 500, for a busy loop and for a call stuck waiting alike; the app keeps serving. (4) the call budget has a floor of 100 ms and the heap runs from 8 MiB to 4 GiB.

## Notes

From the code: the entry module's first run (the load) is under the same call budget; an SQL statement is stopped after 10 s. Defaults are listed in [Command line and node settings](../designs/009-command-line-and-node-settings.md); this corrects the earlier "5 seconds by default" (the README gave "5 s (compose)" with no default).

## Related

- Design: [Console: Cluster](../designs/006-console-cluster.md)
- Decision: [Set fixed default limits for a call, memory and size](../decisions/028-set-fixed-default-limits.md)
- Design: [Command line and node settings](../designs/009-command-line-and-node-settings.md)
