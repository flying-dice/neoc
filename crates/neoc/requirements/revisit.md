---
type: revisit-log
status: "ACTIVE"
---

# Issues to revisit

neoc's own known gaps: things we chose not to finish, with the evidence needed to pick them up again. External projects' defects belong in [`.issues/`](../../../.issues/README.md). Story 030's known differences hold the places where neoc differs from Lute on purpose.

Each entry covers:
- **What:** the gap, and who it affects.
- **Why it is open:** the decision that left it open, with its date and source.
- **Evidence:** reviews, tests and commits.
- **To pick it up:** where to start.

Remove an entry when it is done, linking the change.

## One tokio runtime per VM is documented, not enforced

- **What:** a neoc VM's scheduler (`crates/neoc-vm-core/src/scheduler.rs`) assumes one tokio runtime drives it. An embedder that starts work on runtime A and then calls a scheduler function (`task.wait`, `defer`, a watcher, `serve`) from runtime B on the same VM is unsupported: the call may hang. Runtimes used one after another work only once the VM is drained. Work a dropped runtime left behind (a parked `@neoc/time.sleep` bound to its timer driver, say) is unsupported: it may fail, or stay queued. neoc's own CLI and NeoCloud each drive a VM from a single runtime and are unaffected.
- **Why it is open:** the user decided "one runtime per VM" (2026-12-07). Enforcing it, so that a second runtime gets a clear error instead of a hang, was tried in PR 21 rounds 9-12 and then dropped by the user's decision the same day, because each round of review found new races in the enforcement itself.
- **Evidence:** PR 21 on the `lute` branch, `pr21-round2`:
  - Rounds 7-8 (9bee14df, 110dad69) tried supporting several runtimes, first with a driver handover and then with one driver per runtime. Both had liveness races: an idle former driver took a callback's wake; a wait was left undriven when the replacement runtime went idle; a turn in flight was invisible to a driver about to sleep; a timer stayed bound to a runtime that had stopped.
  - Rounds 9-12 (aedd2ad6, 42d14338, 667243b8, 8f0890be) tried refusing a second runtime with `OTHER_RUNTIME`. Codex's findings, round by round:
    - the check and the claim were not atomic;
    - `serve` bound its port before the check;
    - a run outside any runtime panicked;
    - an aborted loop registered its waiter after the stop broadcast;
    - the check and the admission of work were separate (fixed with a single `claim` helper);
    - five more in round 12: an empty reservation released apart from the work check (a `defer` left queued and undriven); a stopped claim still admitting work; `wait_all` clearing the owner under a running `Scheduler::run`; no rollback when the loop failed to start; the globals not restored if a registration unwinds.
  - The code for each attempt is in those commits, and each finding's regression test is with it.
- **To pick it up:** design ownership as one state machine, with an owner, a driver and admitted work changing together under one lock, before writing any code. Write it as a design in `designs/`, with the races above as its acceptance cases. Consider making the VM hold a runtime handle given by the embedder, instead of discovering the caller's runtime.
