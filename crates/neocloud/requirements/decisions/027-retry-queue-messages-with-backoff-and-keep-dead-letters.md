---
type: decision
decided_on: before 2026-12-02, inferred from the code
---

# Retry queue messages with backoff and keep dead letters

A queue delivers at least once. A handler that raises is retried after a wait that doubles from 2 s to 60 s, up to the queue's `max_retries` (3 by default, so 4 deliveries), and the message then becomes a dead letter that stays until a person redrives it. A message nothing can handle is dead-lettered at once. A message a node held when it died is delivered again after 30 s.

## Rationale

Slow or flaky work is retried without a person, and nothing is lost silently.

## Related

- Story: [Run background work from a queue](../stories/023-run-background-work-from-a-queue.md)
- Story: [Move queues onto Kafka](../stories/027-move-queues-onto-kafka.md)
