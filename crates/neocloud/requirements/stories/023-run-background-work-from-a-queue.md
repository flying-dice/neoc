---
type: story
importance: "Must have"
---

# Run background work from a queue

As an app developer, I want to send messages and handle them with retries and dead letters, so that slow work leaves the request.

## Acceptance criteria

- A message sent with a delay is handled no earlier than the delay; a delay over one day is refused.
- A handler that raises is retried up to `max_retries` and the message then goes to dead letters.
- Delivery is at least once.
- Dead letters can be listed and redriven from the console, API and MCP.
- A message for a queue the app has no handler for, or for an app with no live revision, goes to dead letters at once.

**Status today:** criteria 1, 2, 3, 4, 5 met.

Evidence from the code: (1) a delay is 0 to one day (86,400 s); more is refused with 400 through the API and with an error in `queue.send`, never clamped; Kafka rounds a delay up to a tier. (2) `max_retries` is 3 by default, so a message is delivered 4 times; the wait between deliveries doubles from 2 s to 60 s. (3) a message a node held when it died is delivered again after 30 s. (4) redrive sends all of the app's dead letters back, for every queue. (5) `no consumer for this queue`.

## Notes

Dead letters are kept until redriven; nothing expires them. A failure to load the app is not the message's fault: it is retried after the backoff however often it recurs.

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
- Decision: [Retry queue messages with backoff and keep dead letters](../decisions/027-retry-queue-messages-with-backoff-and-keep-dead-letters.md)
