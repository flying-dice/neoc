---
type: decision
decided_on: before 2026-12-02, inferred from the code
---

# Schedule in UTC to the minute, once

A cron is five fields in UTC, resolved to the minute. Each occurrence is claimed by one node and run once; an occurrence a node claimed and then died running is not run again, and minutes in which no node is up are skipped.

## Rationale

At-most-once with no leader is the cheapest rule that never runs a schedule twice; whether it should be at-least-once is an open question.

## Related

- Story: [Run work on a schedule](../stories/024-run-work-on-a-schedule.md)
