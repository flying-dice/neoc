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

**Evidence.** The probe script and counts are above; the record split is logged in [`.issues/notify/an-fsevents-record-becomes-one-event-per-flag.md`](../../../.issues/notify/an-fsevents-record-becomes-one-event-per-flag.md), and the folder's own event in [`.issues/macos/fsevents-reports-a-folder-made-just-before-it-is-watched.md`](../../../.issues/macos/fsevents-reports-a-folder-made-just-before-it-is-watched.md). Story 030 lists it as a known difference from Lute ([story](../../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md)).
