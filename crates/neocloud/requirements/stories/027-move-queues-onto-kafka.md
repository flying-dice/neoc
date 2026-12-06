---
type: story
importance: "Could have"
---

# Move queues onto Kafka

As a platform engineer, I want to point queues at Kafka or Redpanda, so that I can use the broker I already run.

## Acceptance criteria

- With a broker list configured, queue sends and handlers work as before with delays and dead letters.
- A broker with a log older or newer than the stored offsets is detected and rewound, and queues keep delivering.
- Switching to Kafka does not move queued messages: messages still waiting in Postgres are not delivered while Kafka is configured.

**Status today:** criteria 1, 2, 3 met.

Evidence from the code: (1) checked with Redpanda by `spec/neocloud/test_026_027_ports.py`. (3) they are delivered again if the node goes back to Postgres.

## Notes

From the code: topics use 6 partitions by default (`--kafka-partitions`); nodes share partitions through 10-second leases kept in Postgres, together with committed offsets and dead letters. A delay is rounded up to a tier of 1 s, 5 s, 15 s, 1 min, 5 min, 15 min, 1 h, 6 h or 24 h, so a delayed message can arrive later than on Postgres, never earlier.

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
