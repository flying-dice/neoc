# 2026-12-07 · On macOS, `fs.watch` calls back more often than Lute's

On macOS, `@lute/fs`'s `watch` gives a script the same names as Lute v1.0.0 does, but more callbacks for each change, and either runtime may pass the watched folder's own name first.

**Observation.** A script made a fresh folder, watched it, wrote `watched.txt` in it, and printed each callback for half a second as `name:R` (`event.rename`) or `name:C` (`event.change`). `<dir>` stands for the folder's own name.

| Runtime | What it printed, in 50 runs |
| --- | --- |
| Lute v1.0.0 (the pinned release binary) | `<dir>:C watched.txt:R` in 36, `watched.txt:R` in 13, `watched.txt:R watched.txt:R` in 1 |
| neoc (`neoc run -A`, debug build) | `<dir>:R <dir>:C watched.txt:R watched.txt:C watched.txt:C` in 19 and `watched.txt:R watched.txt:C watched.txt:C` in 11; in the other 20 runs some of those callbacks came twice |

With a 2 s pause between making the folder and watching it, Lute printed `watched.txt:R` alone in 20 of 20 runs.

A single callback for the file is typical of Lute, not guaranteed: in 1 of the 50 runs it called back twice, because FSEvents delivered two records. Either runtime can deliver a change more than once; neoc does so more often.

**Conditions.** macOS (FSEvents), seen on macOS 27.0.1, arm64, on a loaded machine (load average 15 to 80). Lute calls back once for each FSEvents record (libuv 1.50), as a rename when the record says something was created, removed or renamed, and as a change otherwise. neoc reads FSEvents through notify 9, which turns one record into one event for each flag it carries, and neoc calls back once for each of those events. notify also asks FSEvents for no delay where libuv asks for 0.05 s, so neoc gets more records. Both runtimes report the folder's own creation when the folder was made just before the watch began. Linux and Windows were not compared.

**Consequence.** A watcher that acts on the name it is given behaves the same on both runtimes. A watcher that counts callbacks, treats `rename` and `change` as exclusive, or takes the first name as the file's, behaves differently on neoc, or fails on both. Act on the name, once, and ignore any other name ([guide](../neoc.md)).

**Startup, a second finding.** Lute's watch begins a moment after `fs.watch` returns, so it can miss a change made at once; neoc's stream has started by the time `fs.watch` returns, so it avoids that race after the return.

- *Observation:* with 8 copies at once of a script that made a fresh folder, watched it, wrote `ready.txt` once straight after the watch and waited for the callback, one copy on the pinned Lute never got it (killed after 3 minutes, `ready.txt` in its folder). In the half-second probe above, 1 of 20 Lute runs got no callback at all. The `neoc-vm-lute-fs` unit test `a_watcher_calls_back_until_it_is_closed`, which also writes its file straight after the watch, got its callback in all 1,600 of its runs during PR 22 (800 one after another and 800 at 32 at a time, load average 13 to 118).
- *Conditions:* macOS (FSEvents), on a loaded machine. libuv 1.50's `uv__fsevents_init` signals its CoreFoundation thread, which builds the stream later, from the event current then (`kFSEventStreamEventIdSinceNow`). notify 9's `watch` returns only once its stream has started (`FSEventStreamStart`, `src/fsevent.rs`); before that it checks the path, resolves it and reads its metadata, so a change made while `fs.watch` is still setting up can be missed on either runtime.
- *Consequence:* this is only the race after `fs.watch` returns. Neither runtime promises every change: under heavy load FSEvents can drop records and send only a notice that the folder must be rescanned, and neither runtime rescans it. A script that waits for an event should keep making its change until it is seen, and give up after a deadline ([guide](../neoc.md)).

**Evidence.** The probe script and counts are above; Lute's startup race is logged in [`.issues/lute/fs-watch-can-miss-a-change-made-right-after-it-returns.md`](../../../.issues/lute/fs-watch-can-miss-a-change-made-right-after-it-returns.md); the record split is logged in [`.issues/notify/an-fsevents-record-becomes-one-event-per-flag.md`](../../../.issues/notify/an-fsevents-record-becomes-one-event-per-flag.md), and the folder's own event in [`.issues/macos/fsevents-reports-a-folder-made-just-before-it-is-watched.md`](../../../.issues/macos/fsevents-reports-a-folder-made-just-before-it-is-watched.md). Story 030 lists it as a known difference from Lute ([story](../../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md)).
