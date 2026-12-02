---
type: story
importance: "Must have"
---

# Run work on a schedule

As an app developer, I want `crons` in the manifest to call my handler, so that periodic work needs no extra service.

## Acceptance criteria

- Each cron expression calls `on_schedule` with the schedule and the scheduled time.
- Each occurrence runs once across the cluster, including when a node is lost.
- A failed run is logged.
- A manifest with a schedule that is not five fields or is out of range is refused, naming the schedule.

**Status today:** criteria 1, 3, 4 met; criterion 2 partly met (once across the cluster, yes; an occurrence a node claimed and then died running is not run again, and a minute in which every node is down is skipped, with no catch-up).

Evidence from the code: (1) five fields in UTC (`*`, `*/n`, `a`, `a-b`, `a-b/n`, lists); a run starts about a second after the minute. (3) `cron <expression> failed: …` as a warning.

## Notes

A run is under the call budget like any call.

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
- Decision: [Schedule in UTC to the minute, once](../decisions/029-schedule-in-utc-to-the-minute-once.md)
