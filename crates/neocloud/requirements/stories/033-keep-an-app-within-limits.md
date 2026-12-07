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
- A CPU-bound HTTP handler yields at Luau interrupt points so another app can serve on the same host worker before the busy handler completes. The handler keeps its admission slot, its original timeout, and the return values of script-managed coroutines.
- A revision may declare `http_concurrency` from 1 to 32 in its manifest to overlap suspended HTTP handlers per VM. The default is one. Each admitted request has its own deadline. Queue, cron and export calls keep exclusive VM access. Concurrent handlers share the app heap and must tolerate interleaving across yields. In both modes, an HTTP handler resumes when its upstream operation becomes ready, including when readiness coincides with the end of its CPU slice. A handler waiting for more input remains parked.
- An app reads its heap's size with `collectgarbage("count")` (whole KiB, a number) but cannot run a full collection, which the time budget cannot interrupt: `collectgarbage()` and `collectgarbage("collect")` raise `collectgarbage must be called with 'count'` ([neoc's decision 038](../../../neoc/requirements/decisions/038-collectgarbage-is-offered-beyond-lute.md)). An app starts no workers (`@neoc/thread` is not offered), so there is no worker to hold to the same rule.

**Status today:** criteria 1–8 met. Criterion 8 is checked by `features/033-keep-an-app-within-limits.feature` against an app deployed to a running node, and by the sandbox test `a_deployed_app_counts_its_heap_but_cannot_collect`, which loads an app as a node does (`Vm::load`).

Evidence from the code: (1) `time budget exceeded (<n> ms)` answers 500, for a busy loop and for a call stuck waiting alike; the app keeps serving. (4) the call budget has a floor of 100 ms and the heap runs from 8 MiB to 4 GiB.

For criterion 6, sandbox tests check that a busy handler yields to another task and that a nested coroutine's return values are preserved. The [app-neighbour benchmark](../designs/011-app-neighbour-benchmark.md) checks the tail latency under CPU load on a serving node.

For criterion 7, serving-node tests check peak concurrent handlers on a single VM and verify that timing out a busy request allows an overlapping request to finish within its own budget. A sandbox regression checks that I/O which wakes at a CPU slice boundary completes and that an operation still waiting for input sleeps until it is woken.

## Notes

From the code: the entry module's first run (the load) is under the same call budget; an SQL statement is stopped after 10 s. Defaults are listed in [Command line and node settings](../designs/009-command-line-and-node-settings.md); this corrects the earlier "5 seconds by default" (the README gave "5 s (compose)" with no default).

## Related

- Design: [Console: Cluster](../designs/006-console-cluster.md)
- Decision: [Set fixed default limits for a call, memory and size](../decisions/028-set-fixed-default-limits.md)
- Decision (neoc): [`collectgarbage` is offered beyond Lute](../../../neoc/requirements/decisions/038-collectgarbage-is-offered-beyond-lute.md)
- Design: [Command line and node settings](../designs/009-command-line-and-node-settings.md)
